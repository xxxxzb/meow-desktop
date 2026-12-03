//! Subscription whitelist config builder and direct subscription fetcher.
//!
//! Only `proxies`, `proxy-groups`, `proxy-providers`, `rules`, `rule-providers`, and `sub-rules`
//! are taken from subscription YAML; Meowoo owns every other runtime key.

use std::collections::BTreeMap;
use std::time::Duration;

use meowoo_helper_proto::ALLOWED_LAN_SOURCES;
use meowoo_model::format::redact_subscription_url;
use meowoo_model::{AppSettings, OutboundMode};
use serde_json::{Map, Value, json};
use thiserror::Error;

const SUBSCRIPTION_WHITELIST: &[&str] = &[
    "proxies",
    "proxy-groups",
    "proxy-providers",
    "rules",
    "rule-providers",
    "sub-rules",
];

#[derive(Debug, Error)]
pub enum ConfigGenError {
    #[error("YAML parse error: {0}")]
    YamlParse(String),
    #[error("YAML serialize error: {0}")]
    YamlSerialize(String),
    #[error("subscription root must be a YAML mapping")]
    NotAMapping,
    #[error("subscription download from {host} failed: {reason}")]
    DownloadFailed { host: String, reason: String },
}

/// Builds a complete runtime `config.yaml` combining user settings with a whitelisted subscription.
///
/// When `subscription_yaml` is `None`, builds a clean offline bootstrap config (`DIRECT` + `节点选择`).
pub fn build_runtime_config(
    settings: &AppSettings,
    mode: OutboundMode,
    tun_enabled: bool,
    subscription_yaml: Option<&str>,
) -> Result<String, ConfigGenError> {
    let mut out: Map<String, Value> = Map::new();

    // App-owned keys
    out.insert("mixed-port".into(), json!(settings.mixed_port.get()));
    out.insert("mode".into(), json!(mode.as_api_str()));
    out.insert("log-level".into(), json!(settings.log_level.as_api_str()));
    out.insert("ipv6".into(), json!(false));
    out.insert("allow-lan".into(), json!(settings.allow_lan));
    if settings.allow_lan {
        out.insert("bind-address".into(), json!("*"));
        out.insert("lan-allowed-ips".into(), json!(ALLOWED_LAN_SOURCES));
    } else {
        out.insert("bind-address".into(), json!("127.0.0.1"));
    }

    out.insert(
        "dns".into(),
        json!({
            "enable": true,
            "enhanced-mode": settings.dns_mode.as_yaml_str(),
            "fake-ip-range": "198.18.0.1/16",
            "default-nameserver": ["223.5.5.5", "1.1.1.1"],
            "nameserver": [
                settings.dns_upstream,
                "https://223.5.5.5/dns-query"
            ],
            "fake-ip-filter": [
                "*.lan",
                "*.local",
                "localhost.ptlogin2.qq.com",
                "time.*.com",
                "ntp.*.com"
            ]
        }),
    );

    if tun_enabled {
        out.insert(
            "tun".into(),
            json!({
                "enable": true,
                "stack": "system",
                "auto-route": true,
                "dns-hijack": ["any:53"]
            }),
        );
    }

    // Subscription-owned keys (strictly filtered through SUBSCRIPTION_WHITELIST)
    let mut has_groups = false;
    let mut has_rules = false;
    if let Some(raw_yaml) = subscription_yaml {
        let parsed: Value = serde_saphyr::from_str(raw_yaml)
            .map_err(|e| ConfigGenError::YamlParse(e.to_string()))?;
        let Value::Object(map) = parsed else {
            return Err(ConfigGenError::NotAMapping);
        };
        for &allowed in SUBSCRIPTION_WHITELIST {
            if let Some(val) = map.get(allowed) {
                if allowed == "proxy-groups" {
                    has_groups = true;
                }
                if allowed == "rules" {
                    has_rules = true;
                }
                out.insert(allowed.into(), val.clone());
            }
        }
    }

    if !out.contains_key("proxies") {
        out.insert("proxies".into(), json!([]));
    }
    if !has_groups {
        out.insert(
            "proxy-groups".into(),
            json!([
                {
                    "name": "节点选择",
                    "type": "select",
                    "proxies": ["DIRECT"]
                }
            ]),
        );
    }
    if !has_rules {
        out.insert("rules".into(), json!(["MATCH,节点选择"]));
    }

    let ordered: BTreeMap<String, Value> = out.into_iter().collect();
    serde_saphyr::to_string(&ordered).map_err(|e| ConfigGenError::YamlSerialize(e.to_string()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubscriptionUserInfo {
    pub used_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub expire_unix: Option<u64>,
}

/// Parses standard Clash `subscription-userinfo: upload=X; download=Y; total=Z; expire=T` header.
#[must_use]
pub fn parse_subscription_userinfo(header: &str) -> SubscriptionUserInfo {
    let mut upload = None;
    let mut download = None;
    let mut total = None;
    let mut expire = None;
    for part in header.split(';') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        let Ok(num) = v.trim().parse::<u64>() else {
            continue;
        };
        match k.trim().to_ascii_lowercase().as_str() {
            "upload" => upload = Some(num),
            "download" => download = Some(num),
            "total" => total = Some(num),
            "expire" => expire = Some(num),
            _ => {}
        }
    }
    let used_bytes = match (upload, download) {
        (Some(u), Some(d)) => Some(u.saturating_add(d)),
        (Some(u), None) => Some(u),
        (None, Some(d)) => Some(d),
        (None, None) => None,
    };
    SubscriptionUserInfo {
        used_bytes,
        total_bytes: total,
        expire_unix: expire,
    }
}

#[derive(Clone, Debug)]
pub struct SubscriptionFetchResult {
    pub body: String,
    pub userinfo: SubscriptionUserInfo,
    pub node_count: usize,
}

/// Direct HTTP client for downloading subscriptions (never reads `HTTP(S)_PROXY` from env).
#[derive(Clone, Debug)]
pub struct SubscriptionFetcher {
    client: reqwest::Client,
}

impl SubscriptionFetcher {
    pub fn new() -> Result<Self, ConfigGenError> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(20))
            .user_agent("clash.meta/meowoo")
            .build()
            .map_err(|e| ConfigGenError::DownloadFailed {
                host: "client".into(),
                reason: e.to_string(),
            })?;
        Ok(Self { client })
    }

    pub async fn fetch(&self, url: &str) -> Result<SubscriptionFetchResult, ConfigGenError> {
        let host = redact_subscription_url(url);
        let resp =
            self.client
                .get(url)
                .send()
                .await
                .map_err(|e| ConfigGenError::DownloadFailed {
                    host: host.clone(),
                    reason: e.to_string(),
                })?;
        if !resp.status().is_success() {
            return Err(ConfigGenError::DownloadFailed {
                host,
                reason: format!("HTTP {}", resp.status()),
            });
        }
        let userinfo = resp
            .headers()
            .get("subscription-userinfo")
            .and_then(|v| v.to_str().ok())
            .map(parse_subscription_userinfo)
            .unwrap_or_default();
        let body = resp
            .text()
            .await
            .map_err(|e| ConfigGenError::DownloadFailed {
                host,
                reason: e.to_string(),
            })?;
        let (normalized_yaml, node_count) = normalize_profile_content(&body)?;
        Ok(SubscriptionFetchResult {
            body: normalized_yaml,
            userinfo,
            node_count,
        })
    }
}

/// Normalizes a Clash YAML profile, plaintext node-URI list, or Base64 subscription body
/// into a validated Clash YAML string and returns `(yaml, node_count)`.
pub fn normalize_profile_content(raw: &str) -> Result<(String, usize), ConfigGenError> {
    if let Ok(Value::Object(map)) = serde_saphyr::from_str::<Value>(raw) {
        let is_clash = map.contains_key("proxies")
            || map.contains_key("proxy-groups")
            || map.contains_key("proxy-providers")
            || map.contains_key("rules");
        if is_clash {
            let count = map
                .get("proxies")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            return Ok((raw.to_string(), count));
        }
    }
    if let Some((yaml, count)) = crate::uri_convert::convert_uri_subscription_to_yaml(raw) {
        return Ok((yaml, count));
    }
    Err(ConfigGenError::NotAMapping)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist_strips_foreign_controller_dns_and_tun_keys() {
        let sub = r#"
external-controller: 0.0.0.0:9090
secret: leaked
mixed-port: 1234
tun:
  enable: true
dns:
  listen: 0.0.0.0:53
proxies:
  - name: JP-01
    type: direct
proxy-groups:
  - name: 节点选择
    type: select
    proxies:
      - JP-01
rules:
  - MATCH,节点选择
"#;
        let settings = AppSettings::default();
        let out_yaml =
            build_runtime_config(&settings, OutboundMode::Rule, false, Some(sub)).unwrap();
        let parsed: Value = serde_saphyr::from_str(&out_yaml).unwrap();
        assert_eq!(parsed["mixed-port"], 7890);
        assert!(parsed.get("external-controller").is_none());
        assert!(parsed.get("secret").is_none());
        assert!(parsed.get("tun").is_none());
        assert_eq!(parsed["proxies"][0]["name"], "JP-01");
        assert_eq!(parsed["bind-address"], "127.0.0.1");
    }

    #[test]
    fn parses_subscription_userinfo_header() {
        let info =
            parse_subscription_userinfo("upload=100; download=250; total=1000; expire=1800000000");
        assert_eq!(info.used_bytes, Some(350));
        assert_eq!(info.total_bytes, Some(1000));
        assert_eq!(info.expire_unix, Some(1_800_000_000));
    }

    #[test]
    fn tun_enabled_emits_supported_meow_tun_section_only_when_requested() {
        let settings = AppSettings::default();
        let off_yaml = build_runtime_config(&settings, OutboundMode::Rule, false, None).unwrap();
        let off_parsed: Value = serde_saphyr::from_str(&off_yaml).unwrap();
        assert!(off_parsed.get("tun").is_none());

        let on_yaml = build_runtime_config(&settings, OutboundMode::Rule, true, None).unwrap();
        let on_parsed: Value = serde_saphyr::from_str(&on_yaml).unwrap();
        assert_eq!(on_parsed["tun"]["enable"], true);
        assert_eq!(on_parsed["tun"]["stack"], "system");
        assert_eq!(on_parsed["tun"]["auto-route"], true);
        assert_eq!(on_parsed["tun"]["dns-hijack"], json!(["any:53"]));
    }
}
