//! User settings, subscription metadata (credentials stay in Keychain), and system takeover states.

use serde::{Deserialize, Serialize};

use crate::types::{DnsMode, LogLevel, Port, ThemePreference, UpdateChannel};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubscriptionKind {
    Remote,
    LocalFile,
}

/// Non-secret metadata for a subscription or local profile.
///
/// The actual subscription URL is treated as a credential and stored in the OS keychain
/// under `subscription:<id>`. Only the redacted host or filename is stored here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubscriptionMeta {
    pub id: String,
    pub name: String,
    pub kind: SubscriptionKind,
    pub source_label: String,
    pub node_count: usize,
    pub used_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub expire_date: Option<String>,
    pub updated_label: Option<String>,
}

impl Default for SubscriptionMeta {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: SubscriptionKind::Remote,
            source_label: String::new(),
            node_count: 0,
            used_bytes: None,
            total_bytes: None,
            expire_date: None,
            updated_label: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub mixed_port: Port,
    pub allow_lan: bool,
    pub dns_mode: DnsMode,
    pub dns_upstream: String,
    pub log_level: LogLevel,
    pub launch_at_login: bool,
    pub update_channel: UpdateChannel,
    pub active_subscription_id: Option<String>,
    pub subscriptions: Vec<SubscriptionMeta>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            mixed_port: Port::DEFAULT_MIXED,
            allow_lan: false,
            dns_mode: DnsMode::FakeIp,
            dns_upstream: "https://1.1.1.1/dns-query".into(),
            log_level: LogLevel::Info,
            launch_at_login: false,
            update_channel: UpdateChannel::Stable,
            active_subscription_id: None,
            subscriptions: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SystemProxyState {
    #[default]
    Off,
    Ours {
        port: u16,
    },
    OtherApp {
        endpoint: String,
    },
}

impl SystemProxyState {
    #[must_use]
    pub fn is_ours(&self) -> bool {
        matches!(self, Self::Ours { .. })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TunStatus {
    #[default]
    Off,
    InstallingHelper,
    Running,
    BlockedByOther {
        reason: String,
    },
    HelperVersionMismatch {
        installed: u32,
        expected: u32,
    },
}

impl TunStatus {
    #[must_use]
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Running)
    }
}
