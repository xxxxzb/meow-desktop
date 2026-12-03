//! Subscription whitelist config builder and direct subscription fetcher.
//!
//! Only `proxies`, `proxy-groups`, `proxy-providers`, `rules`, `rule-providers`, and `sub-rules`
//! are taken from subscription YAML; Meowoo owns every other runtime key.

use std::collections::BTreeMap;
use std::time::Duration;

use meowoo_helper_proto::ALLOWED_LAN_SOURCES;
use meowoo_model::format::redact_subscription_url;
use meowoo_model::{AppSettings, OutboundMode, ResolvedRules, RuleOverlay, apply_rule_overlay};
use serde_json::{Map, Value, json};
use thiserror::Error;

const DEFAULT_BOOTSTRAP_RULE: &str = "MATCH,节点选择";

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

/// Extracts the base `rules` list from a subscription YAML (or the default bootstrap rule when
/// no subscription or no `rules` array is present).
pub fn extract_base_rules(subscription_yaml: Option<&str>) -> Result<Vec<String>, ConfigGenError> {
    let Some(raw_yaml) = subscription_yaml else {
        return Ok(vec![DEFAULT_BOOTSTRAP_RULE.into()]);
    };
    let parsed: Value =
        serde_saphyr::from_str(raw_yaml).map_err(|e| ConfigGenError::YamlParse(e.to_string()))?;
    let Value::Object(map) = parsed else {
        return Err(ConfigGenError::NotAMapping);
    };
    Ok(extract_base_rules_from_map(&map))
}

fn extract_base_rules_from_map(map: &Map<String, Value>) -> Vec<String> {
    match map.get("rules") {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => vec![DEFAULT_BOOTSTRAP_RULE.into()],
    }
}

/// Resolves the merged runtime rule list (and disabled flags) for a subscription + optional overlay.
pub fn resolve_runtime_rules(
    subscription_yaml: Option<&str>,
    overlay: Option<&RuleOverlay>,
) -> Result<ResolvedRules, ConfigGenError> {
    let base = extract_base_rules(subscription_yaml)?;
    Ok(apply_rule_overlay(&base, overlay))
}

/// Builds a complete runtime `config.yaml` combining user settings (including the active scope's
/// `RuleOverlay`) with a whitelisted subscription.
///
/// When `subscription_yaml` is `None`, builds a clean offline bootstrap config (`DIRECT` + `节点选择`).
pub fn build_runtime_config(
    settings: &AppSettings,
    mode: OutboundMode,
    tun_enabled: bool,
    subscription_yaml: Option<&str>,
) -> Result<String, ConfigGenError> {
    build_runtime_config_with_overlay(
        settings,
        mode,
        tun_enabled,
        subscription_yaml,
        settings.active_rule_overlay(),
    )
}

/// Builds a complete runtime `config.yaml` using an explicit `RuleOverlay` (e.g. when validating a
/// candidate subscription before making it active).
pub fn build_runtime_config_with_overlay(
    settings: &AppSettings,
    mode: OutboundMode,
    tun_enabled: bool,
    subscription_yaml: Option<&str>,
    overlay: Option<&RuleOverlay>,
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
    let mut base_rules = vec![DEFAULT_BOOTSTRAP_RULE.to_string()];
    if let Some(raw_yaml) = subscription_yaml {
        let parsed: Value = serde_saphyr::from_str(raw_yaml)
            .map_err(|e| ConfigGenError::YamlParse(e.to_string()))?;
        let Value::Object(map) = parsed else {
            return Err(ConfigGenError::NotAMapping);
        };
        base_rules = extract_base_rules_from_map(&map);
        for &allowed in SUBSCRIPTION_WHITELIST {
            if allowed == "rules" {
                continue;
            }
            if let Some(val) = map.get(allowed) {
                if allowed == "proxy-groups" {
                    has_groups = true;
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

    let resolved_rules = apply_rule_overlay(&base_rules, overlay);
    out.insert(
        "rules".into(),
        Value::Array(
            resolved_rules
                .raw_rules()
                .into_iter()
                .map(Value::String)
                .collect(),
        ),
    );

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

    #[test]
    fn runtime_config_applies_scoped_rule_overlay_without_corrupting_yaml() {
        use meowoo_model::{RulePlacement, RuleRef};

        let sub_yaml = r#"
proxies:
  - name: JP-01
    type: direct
proxy-groups:
  - name: 节点选择
    type: select
    proxies:
      - JP-01
rules:
  - DOMAIN-SUFFIX,alpha.test,DIRECT
  - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve
  - MATCH,节点选择
"#;
        let base_rules = extract_base_rules(Some(sub_yaml)).unwrap();
        let mut settings = AppSettings {
            active_subscription_id: Some("sub-a".into()),
            ..AppSettings::default()
        };
        {
            let ov = settings.active_rule_overlay_mut();
            ov.record_append("DOMAIN-SUFFIX,custom.test,节点选择");
            ov.record_append("DOMAIN-KEYWORD,colon:quote'test,DIRECT");
            ov.record_move(
                RuleRef::new("DOMAIN-SUFFIX,custom.test,节点选择", 0),
                RulePlacement::Top,
                &base_rules,
            );
            ov.set_disabled(
                RuleRef::new("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve", 0),
                true,
            );
        }

        let yaml =
            build_runtime_config(&settings, OutboundMode::Rule, false, Some(sub_yaml)).unwrap();
        let parsed: Value = serde_saphyr::from_str(&yaml).unwrap();
        assert_eq!(
            parsed["rules"],
            json!([
                "DOMAIN-SUFFIX,custom.test,节点选择",
                "DOMAIN-SUFFIX,alpha.test,DIRECT",
                "IP-CIDR,10.0.0.0/8,DIRECT,no-resolve",
                "MATCH,节点选择",
                "DOMAIN-KEYWORD,colon:quote'test,DIRECT",
            ])
        );

        let resolved =
            resolve_runtime_rules(Some(sub_yaml), settings.active_rule_overlay()).unwrap();
        assert_eq!(resolved.raw_rules().len(), 5);
        assert!(resolved.entries[2].disabled);
        assert!(!resolved.entries[0].disabled);

        // Switching to sub-b isolates sub-a's overlay completely.
        settings.active_subscription_id = Some("sub-b".into());
        let sub_b_yaml =
            build_runtime_config(&settings, OutboundMode::Rule, false, Some(sub_yaml)).unwrap();
        let parsed_b: Value = serde_saphyr::from_str(&sub_b_yaml).unwrap();
        assert_eq!(
            parsed_b["rules"],
            json!([
                "DOMAIN-SUFFIX,alpha.test,DIRECT",
                "IP-CIDR,10.0.0.0/8,DIRECT,no-resolve",
                "MATCH,节点选择",
            ])
        );
    }

    #[test]
    fn bootstrap_config_and_subscription_refresh_preserve_overlay() {
        use meowoo_model::{RulePlacement, RuleRef};

        // 1. Bootstrap (no active subscription)
        let mut settings = AppSettings::default();
        let boot_base = extract_base_rules(None).unwrap();
        {
            let ov = settings.active_rule_overlay_mut();
            ov.record_append("DOMAIN-SUFFIX,boot.test,DIRECT");
            ov.record_move(
                RuleRef::new("DOMAIN-SUFFIX,boot.test,DIRECT", 0),
                RulePlacement::Top,
                &boot_base,
            );
        }
        let boot_yaml = build_runtime_config(&settings, OutboundMode::Rule, false, None).unwrap();
        let parsed_boot: Value = serde_saphyr::from_str(&boot_yaml).unwrap();
        assert_eq!(
            parsed_boot["rules"],
            json!(["DOMAIN-SUFFIX,boot.test,DIRECT", "MATCH,节点选择"])
        );

        // 2. Subscription refresh keeps user overlay merged cleanly over updated upstream rules.
        let sub_v1 =
            "rules:\n  - DOMAIN,a.test,DIRECT\n  - DOMAIN,b.test,DIRECT\n  - MATCH,节点选择\n";
        let sub_v2 =
            "rules:\n  - DOMAIN,a.test,DIRECT\n  - DOMAIN,new.test,DIRECT\n  - MATCH,节点选择\n";
        settings.active_subscription_id = Some("sub-1".into());
        let v1_base = extract_base_rules(Some(sub_v1)).unwrap();
        {
            let ov = settings.active_rule_overlay_mut();
            ov.record_append("DOMAIN-SUFFIX,pinned.test,DIRECT");
            ov.record_move(
                RuleRef::new("DOMAIN-SUFFIX,pinned.test,DIRECT", 0),
                RulePlacement::Top,
                &v1_base,
            );
            ov.set_disabled(RuleRef::new("DOMAIN,b.test,DIRECT", 0), true);
            ov.set_disabled(RuleRef::new("DOMAIN,a.test,DIRECT", 0), true);
        }
        let refreshed_yaml =
            build_runtime_config(&settings, OutboundMode::Rule, false, Some(sub_v2)).unwrap();
        let parsed_v2: Value = serde_saphyr::from_str(&refreshed_yaml).unwrap();
        assert_eq!(
            parsed_v2["rules"],
            json!([
                "DOMAIN-SUFFIX,pinned.test,DIRECT",
                "DOMAIN,a.test,DIRECT",
                "DOMAIN,new.test,DIRECT",
                "MATCH,节点选择",
            ])
        );
        let resolved_v2 =
            resolve_runtime_rules(Some(sub_v2), settings.active_rule_overlay()).unwrap();
        assert!(!resolved_v2.entries[0].disabled);
        assert!(resolved_v2.entries[1].disabled);
        assert!(!resolved_v2.entries[2].disabled);
        assert!(!resolved_v2.entries[3].disabled);
    }
}
