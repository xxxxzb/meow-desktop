//! Lenient mihomo/meow-api wire types (`#[serde(default)]`, unknown fields ignored).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::types::LogLevel;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VersionInfo {
    pub version: String,
    pub meta: bool,
    pub api: Option<String>,
    pub features: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficSample {
    pub up: u64,
    pub down: u64,
    #[serde(rename = "upTotal")]
    pub up_total: u64,
    #[serde(rename = "downTotal")]
    pub down_total: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemorySample {
    pub inuse: u64,
    pub oslimit: u64,
}

/// Dual-process physical memory reading in bytes (Meow GUI client + supervised `meow` proxy core).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProcessMemorySnapshot {
    /// Physical memory footprint of the Meow Desktop GUI process (`None` before first sample).
    pub client_bytes: Option<u64>,
    /// Physical memory footprint of the supervised `meow` core process (`None` when stopped/unavailable).
    pub core_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxyTrafficTotals {
    pub upload: u64,
    pub download: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StatisticsSnapshot {
    pub upload_total: u64,
    pub download_total: u64,
    pub proxies: BTreeMap<String, ProxyTrafficTotals>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DelayHistoryEntry {
    pub time: String,
    pub delay: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxyNode {
    pub name: String,
    #[serde(rename = "type")]
    pub proxy_type: String,
    pub alive: bool,
    pub history: Vec<DelayHistoryEntry>,
    pub udp: bool,
    pub all: Option<Vec<String>>,
    pub now: Option<String>,
    pub fixed: Option<String>,
    #[serde(rename = "testUrl")]
    pub test_url: Option<String>,
    #[serde(rename = "expectedStatus")]
    pub expected_status: Option<String>,
    pub delay: Option<u16>,
    #[serde(rename = "provider-name")]
    pub provider_name: String,
    pub hidden: Option<bool>,
    pub icon: Option<String>,
}

impl ProxyNode {
    #[must_use]
    pub fn is_group(&self) -> bool {
        self.all.is_some()
    }

    #[must_use]
    pub fn is_builtin(&self) -> bool {
        matches!(
            self.name.as_str(),
            "DIRECT"
                | "REJECT"
                | "REJECT-DROP"
                | "PASS"
                | "PASS-RULE"
                | "COMPATIBLE"
                | "GLOBAL"
                | "BLOCK"
                | "DNS"
        ) || matches!(
            self.proxy_type.as_str(),
            "RejectDrop" | "Pass" | "PassRule" | "Compatible" | "Rematch" | "Dns"
        )
    }

    #[must_use]
    pub fn is_selectable(&self) -> bool {
        self.is_group()
            && matches!(
                self.proxy_type.as_str(),
                "Selector" | "URLTest" | "Fallback"
            )
    }

    #[must_use]
    pub fn latest_delay_ms(&self) -> Option<u16> {
        if let Some(d) = self.delay.filter(|&d| d > 0) {
            return Some(d);
        }
        self.history.last().map(|h| h.delay).filter(|&d| d > 0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxiesSnapshot {
    pub proxies: BTreeMap<String, ProxyNode>,
}

impl ProxiesSnapshot {
    /// Returns visible strategy groups ordered with `Selector`/`URLTest`/`Fallback` first.
    #[must_use]
    pub fn visible_groups(&self) -> Vec<&ProxyNode> {
        let mut groups: Vec<&ProxyNode> = self
            .proxies
            .values()
            .filter(|p| p.is_group() && p.name != "GLOBAL" && !p.hidden.unwrap_or(false))
            .collect();
        groups.sort_by(|a, b| {
            let rank = |p: &ProxyNode| match p.proxy_type.as_str() {
                "Selector" => 0,
                "URLTest" => 1,
                "Fallback" => 2,
                _ => 3,
            };
            rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
        });
        groups
    }

    /// Counts non-group, non-builtin leaf proxy nodes.
    #[must_use]
    pub fn leaf_node_count(&self) -> usize {
        self.proxies
            .values()
            .filter(|p| !p.is_group() && !p.is_builtin())
            .count()
    }

    /// Follows `now` links from `start_group` until reaching a leaf node, breaking any cycle.
    #[must_use]
    pub fn resolve_chain(&self, start_group: &str) -> Vec<String> {
        let mut chain = Vec::new();
        let mut visited = HashSet::new();
        let mut current = start_group.to_string();
        while visited.insert(current.clone()) {
            chain.push(current.clone());
            let Some(node) = self.proxies.get(&current) else {
                break;
            };
            let Some(next) = node.now.as_deref().filter(|s| !s.is_empty()) else {
                break;
            };
            current = next.to_string();
        }
        chain
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionMetadata {
    pub network: String,
    #[serde(rename = "type")]
    pub conn_type: String,
    #[serde(rename = "sourceIP")]
    pub source_ip: String,
    #[serde(rename = "destinationIP")]
    pub destination_ip: String,
    #[serde(rename = "sourcePort")]
    pub source_port: u16,
    #[serde(rename = "destinationPort")]
    pub destination_port: u16,
    pub host: String,
    #[serde(rename = "dnsMode")]
    pub dns_mode: String,
    pub process: String,
    #[serde(rename = "processPath")]
    pub process_path: String,
    #[serde(rename = "sniffHost")]
    pub sniff_host: String,
    #[serde(rename = "inboundName")]
    pub inbound_name: String,
    #[serde(rename = "inboundPort")]
    pub inbound_port: u16,
}

impl ConnectionMetadata {
    #[must_use]
    pub fn display_host(&self) -> &str {
        if !self.host.is_empty() {
            &self.host
        } else if !self.sniff_host.is_empty() {
            &self.sniff_host
        } else if !self.destination_ip.is_empty() {
            &self.destination_ip
        } else {
            "—"
        }
    }

    #[must_use]
    pub fn display_process(&self) -> &str {
        if !self.process.is_empty() {
            &self.process
        } else {
            "未知进程"
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionEntry {
    pub id: String,
    pub metadata: ConnectionMetadata,
    pub upload: u64,
    pub download: u64,
    pub start: String,
    pub chains: Vec<String>,
    pub rule: String,
    #[serde(rename = "rulePayload")]
    pub rule_payload: String,
    /// Client-computed instantaneous download rate (bytes/sec) between polls.
    #[serde(skip)]
    pub down_speed: u64,
    /// Client-computed instantaneous upload rate (bytes/sec) between polls.
    #[serde(skip)]
    pub up_speed: u64,
}

impl ConnectionEntry {
    #[must_use]
    pub fn is_direct(&self) -> bool {
        self.chains
            .first()
            .is_some_and(|c| c.eq_ignore_ascii_case("DIRECT"))
            || self
                .chains
                .last()
                .is_some_and(|c| c.eq_ignore_ascii_case("DIRECT"))
    }

    #[must_use]
    pub fn display_rule(&self) -> String {
        if self.rule_payload.is_empty() {
            self.rule.clone()
        } else {
            format!("{},{}", self.rule, self.rule_payload)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ConnectionsSnapshot {
    pub upload_total: u64,
    pub download_total: u64,
    pub memory: u64,
    pub connections: Vec<ConnectionEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RuleExtra {
    pub disabled: bool,
    pub hit_count: u64,
    pub hit_at: String,
    pub miss_count: u64,
    pub miss_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleEntry {
    pub index: usize,
    #[serde(rename = "type")]
    pub rule_type: String,
    pub payload: String,
    pub proxy: String,
    pub size: i64,
    pub extra: RuleExtra,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RulesSnapshot {
    pub rules: Vec<RuleEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleProviderEntry {
    pub name: String,
    #[serde(rename = "type")]
    pub provider_type: String,
    pub behavior: String,
    pub format: String,
    #[serde(rename = "ruleCount")]
    pub rule_count: usize,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
    #[serde(rename = "vehicleType")]
    pub vehicle_type: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleProvidersSnapshot {
    pub providers: BTreeMap<String, RuleProviderEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DnsQueryAnswer {
    pub name: String,
    pub answer: Option<String>,
    pub is_fake_ip: bool,
    pub source: String,
    pub elapsed_ms: f64,
    pub ttl: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DnsResultEntry {
    pub name: String,
    pub ips: Vec<String>,
    pub from_server: Option<String>,
    pub ttl: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogEntry {
    pub id: u64,
    pub timestamp: String,
    pub level: LogLevel,
    pub module: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoreConfigSnapshot {
    pub mode: String,
    #[serde(rename = "log-level")]
    pub log_level: String,
    #[serde(rename = "mixed-port")]
    pub mixed_port: u16,
    #[serde(rename = "socks-port")]
    pub socks_port: u16,
    #[serde(rename = "port")]
    pub http_port: u16,
    #[serde(rename = "allow-lan")]
    pub allow_lan: bool,
    #[serde(rename = "bind-address")]
    pub bind_address: String,
    pub ipv6: bool,
    #[serde(rename = "tun-enable")]
    pub tun_enable: bool,
}

/// Runtime capability flags discovered by probing the running core rather than guessing by version.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoreCapabilities {
    pub statistics: bool,
    pub rules_disable: bool,
    pub rules_reorder: bool,
    pub rules_append: bool,
    pub dns_results: bool,
    pub dns_cache_stats: bool,
    pub dns_fakeip_pool_stats: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DnsCacheStats {
    pub entries: u64,
    pub hit_rate_pct: f64,
    pub fakeip_used: u64,
    pub fakeip_capacity: u64,
    pub fakeip_cidr: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_chain_and_breaks_cycles() {
        let mut snap = ProxiesSnapshot::default();
        snap.proxies.insert(
            "A".into(),
            ProxyNode {
                name: "A".into(),
                proxy_type: "Selector".into(),
                all: Some(vec!["B".into()]),
                now: Some("B".into()),
                ..Default::default()
            },
        );
        snap.proxies.insert(
            "B".into(),
            ProxyNode {
                name: "B".into(),
                proxy_type: "URLTest".into(),
                all: Some(vec!["A".into()]),
                now: Some("A".into()),
                ..Default::default()
            },
        );
        assert_eq!(snap.resolve_chain("A"), vec!["A", "B"]);
    }

    #[test]
    fn leaf_node_count_ignores_all_meow_builtins_and_bootstrap_group() {
        let mut snap = ProxiesSnapshot::default();
        for (name, kind) in [
            ("DIRECT", "Direct"),
            ("REJECT", "Reject"),
            ("REJECT-DROP", "RejectDrop"),
            ("COMPATIBLE", "Compatible"),
            ("PASS", "Pass"),
            ("PASS-RULE", "PassRule"),
        ] {
            snap.proxies.insert(
                name.into(),
                ProxyNode {
                    name: name.into(),
                    proxy_type: kind.into(),
                    ..Default::default()
                },
            );
        }
        snap.proxies.insert(
            "GLOBAL".into(),
            ProxyNode {
                name: "GLOBAL".into(),
                proxy_type: "Selector".into(),
                all: Some(vec!["DIRECT".into()]),
                now: Some("DIRECT".into()),
                ..Default::default()
            },
        );
        snap.proxies.insert(
            "节点选择".into(),
            ProxyNode {
                name: "节点选择".into(),
                proxy_type: "Selector".into(),
                all: Some(vec!["DIRECT".into()]),
                now: Some("DIRECT".into()),
                ..Default::default()
            },
        );
        assert_eq!(snap.leaf_node_count(), 0);
    }
}
