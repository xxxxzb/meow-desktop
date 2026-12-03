//! Safe macOS system proxy controller:
//! - Automatically replaces dead local loopback leftovers when the user enables Meowoo's system proxy.
//! - Surfaces explicit conflicts (active local listener, remote proxy, or PAC Auto-Config) for user confirmation.
//! - Disables PAC Auto-Config when taking over so `inspect(active_port)` stably reports `Ours`.
//! - Only modifies or clears proxies that still point at Meowoo's own loopback port.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::process::Command;
use std::time::Duration;

use meowoo_model::{PAC_AUTO_CONFIG_ENDPOINT, SystemProxyConflictKind, SystemProxyState};
use thiserror::Error;

/// Short timeout for probing whether a local loopback proxy port still has an active listener.
const LOOPBACK_PROBE_TIMEOUT: Duration = Duration::from_millis(120);

const BYPASS_DOMAINS: &[&str] = &[
    "127.0.0.1",
    "localhost",
    "*.local",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "100.64.0.0/10",
    "198.18.0.0/15",
    "::1",
];

#[derive(Debug, Error)]
pub enum SystemProxyError {
    #[error("OS command failed: {0}")]
    Command(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProxyEndpoint {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OsProxySnapshot {
    pub http: ProxyEndpoint,
    pub https: ProxyEndpoint,
    pub socks: ProxyEndpoint,
    pub auto_config: bool,
}

impl OsProxySnapshot {
    #[must_use]
    pub fn classify(&self, our_port: u16) -> SystemProxyState {
        if self.auto_config {
            return SystemProxyState::OtherApp {
                endpoint: PAC_AUTO_CONFIG_ENDPOINT.into(),
            };
        }
        if let Some(other) = self.foreign_endpoints(our_port).into_iter().next() {
            return SystemProxyState::OtherApp {
                endpoint: format_host_port(&other.host, other.port),
            };
        }
        if is_our_endpoint(&self.http, our_port)
            || is_our_endpoint(&self.https, our_port)
            || is_our_endpoint(&self.socks, our_port)
        {
            SystemProxyState::Ours { port: our_port }
        } else {
            SystemProxyState::Off
        }
    }

    fn foreign_endpoints(&self, our_port: u16) -> Vec<&ProxyEndpoint> {
        [&self.http, &self.https, &self.socks]
            .into_iter()
            .filter(|ep| ep.enabled && !is_our_endpoint(ep, our_port))
            .collect()
    }
}

fn is_our_endpoint(ep: &ProxyEndpoint, our_port: u16) -> bool {
    ep.enabled && matches!(ep.host.as_str(), "127.0.0.1" | "localhost") && ep.port == our_port
}

fn format_host_port(host: &str, port: u16) -> String {
    let trimmed = host.trim();
    if trimmed.contains(':') && !(trimmed.starts_with('[') && trimmed.ends_with(']')) {
        format!("[{trimmed}]:{port}")
    } else {
        format!("{trimmed}:{port}")
    }
}

/// Returns whether `host` refers to the local loopback interface (`127.0.0.0/8`, `::1`, or `localhost`).
#[must_use]
pub fn is_loopback_host(host: &str) -> bool {
    let trimmed = host.trim();
    if trimmed.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let unbracketed = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    unbracketed
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

/// Probes whether a local loopback `host:port` currently has an active TCP listener.
///
/// Fails closed (`true`) on ambiguous errors such as timeouts so we never silently overwrite
/// a slow or filtered listener without user confirmation.
#[must_use]
pub fn probe_loopback_endpoint_alive(host: &str, port: u16, timeout: Duration) -> bool {
    if port == 0 {
        return false;
    }
    let trimmed = host.trim();
    let addrs: Vec<SocketAddr> = if trimmed.eq_ignore_ascii_case("localhost") {
        vec![
            SocketAddr::from(([127, 0, 0, 1], port)),
            SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port)),
        ]
    } else {
        let unbracketed = trimmed
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(trimmed);
        match unbracketed.parse::<IpAddr>() {
            Ok(ip) if ip.is_loopback() => vec![SocketAddr::new(ip, port)],
            _ => return true,
        }
    };

    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(stream) => {
                drop(stream);
                return true;
            }
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::ConnectionRefused
                        | ErrorKind::AddrNotAvailable
                        | ErrorKind::NetworkUnreachable
                ) => {}
            Err(_) => return true,
        }
    }
    false
}

/// Parses `scutil --proxy` output into an [`OsProxySnapshot`].
#[must_use]
pub fn parse_scutil_proxy(output: &str) -> OsProxySnapshot {
    let mut kv: HashMap<&str, &str> = HashMap::new();
    for line in output.lines() {
        if let Some((k, v)) = line.split_once(" : ") {
            kv.insert(k.trim(), v.trim());
        }
    }
    let ep = |prefix: &str| {
        let en = kv.get(format!("{prefix}Enable").as_str()).copied() == Some("1");
        let host = kv
            .get(format!("{prefix}Proxy").as_str())
            .copied()
            .unwrap_or("")
            .to_string();
        let port = kv
            .get(format!("{prefix}Port").as_str())
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        ProxyEndpoint {
            enabled: en,
            host,
            port,
        }
    };
    OsProxySnapshot {
        http: ep("HTTP"),
        https: ep("HTTPS"),
        socks: ep("SOCKS"),
        auto_config: kv.get("ProxyAutoConfigEnable").copied() == Some("1"),
    }
}

/// Result of attempting to enable Meowoo's system proxy with automatic stale-loopback recovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnableSystemProxyOutcome {
    /// Enabled cleanly when the proxy was off or already pointing at Meowoo.
    Enabled(SystemProxyState),
    /// Previous proxy pointed solely to dead local loopback endpoint(s) and was replaced automatically.
    ReplacedStale {
        state: SystemProxyState,
        stale_endpoint: String,
    },
    /// Another active local proxy, remote proxy, or PAC Auto-Config is active and requires confirmation.
    Conflict {
        endpoint: String,
        kind: SystemProxyConflictKind,
    },
}

/// Result of toggling Meowoo's system proxy from the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToggleSystemProxyOutcome {
    /// Disabled because the system proxy was pointing at Meowoo.
    Disabled(SystemProxyState),
    /// Enabled cleanly when previously off.
    Enabled(SystemProxyState),
    /// Replaced stale dead local loopback leftover(s) automatically.
    ReplacedStale {
        state: SystemProxyState,
        stale_endpoint: String,
    },
    /// Encountered an active local listener, remote endpoint, or PAC Auto-Config; confirmation needed.
    Conflict {
        endpoint: String,
        kind: SystemProxyConflictKind,
    },
}

pub trait SystemProxyBackend: Send + Sync {
    fn current(&self) -> Result<OsProxySnapshot, SystemProxyError>;
    fn set(&self, host: &str, port: u16, bypass: &[&str]) -> Result<(), SystemProxyError>;
    fn clear(&self) -> Result<(), SystemProxyError>;

    /// Returns whether a local loopback `host:port` is actively accepting TCP connections.
    fn is_loopback_endpoint_alive(&self, host: &str, port: u16) -> bool {
        probe_loopback_endpoint_alive(host, port, LOOPBACK_PROBE_TIMEOUT)
    }
}

pub struct SystemProxyService<B: SystemProxyBackend> {
    backend: B,
}

impl<B: SystemProxyBackend> SystemProxyService<B> {
    #[must_use]
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    pub fn inspect(&self, our_port: u16) -> Result<SystemProxyState, SystemProxyError> {
        Ok(self.backend.current()?.classify(our_port))
    }

    /// Enables Meowoo's system proxy, automatically replacing dead local loopback leftovers and
    /// reporting a structured conflict when an active local proxy, remote proxy, or PAC is configured.
    pub fn enable(&self, our_port: u16) -> Result<EnableSystemProxyOutcome, SystemProxyError> {
        let snapshot = self.backend.current()?;
        self.enable_from_snapshot(&snapshot, our_port)
    }

    /// Toggles Meowoo's system proxy in a single snapshot read: disables if ours, otherwise enables
    /// via [`Self::enable`].
    pub fn toggle(&self, our_port: u16) -> Result<ToggleSystemProxyOutcome, SystemProxyError> {
        let snapshot = self.backend.current()?;
        if snapshot.classify(our_port).is_ours() {
            self.backend.clear()?;
            return Ok(ToggleSystemProxyOutcome::Disabled(SystemProxyState::Off));
        }
        match self.enable_from_snapshot(&snapshot, our_port)? {
            EnableSystemProxyOutcome::Enabled(state) => {
                Ok(ToggleSystemProxyOutcome::Enabled(state))
            }
            EnableSystemProxyOutcome::ReplacedStale {
                state,
                stale_endpoint,
            } => Ok(ToggleSystemProxyOutcome::ReplacedStale {
                state,
                stale_endpoint,
            }),
            EnableSystemProxyOutcome::Conflict { endpoint, kind } => {
                Ok(ToggleSystemProxyOutcome::Conflict { endpoint, kind })
            }
        }
    }

    /// Unconditionally overwrites the macOS system proxy (including disabling PAC Auto-Config)
    /// to point at Meowoo's `127.0.0.1:<our_port>` after explicit user confirmation.
    pub fn force_takeover(&self, our_port: u16) -> Result<SystemProxyState, SystemProxyError> {
        self.backend.set("127.0.0.1", our_port, BYPASS_DOMAINS)?;
        Ok(SystemProxyState::Ours { port: our_port })
    }

    /// Disables the system proxy ONLY if it currently points at `our_port`.
    pub fn disable_if_ours(&self, our_port: u16) -> Result<SystemProxyState, SystemProxyError> {
        let state = self.inspect(our_port)?;
        if state.is_ours() {
            self.backend.clear()?;
            Ok(SystemProxyState::Off)
        } else {
            Ok(state)
        }
    }

    /// Updates the system proxy port ONLY if it currently points at `old_port`.
    pub fn follow_port(
        &self,
        old_port: u16,
        new_port: u16,
    ) -> Result<SystemProxyState, SystemProxyError> {
        if self.inspect(old_port)?.is_ours() {
            self.backend.set("127.0.0.1", new_port, BYPASS_DOMAINS)?;
            Ok(SystemProxyState::Ours { port: new_port })
        } else {
            self.inspect(new_port)
        }
    }

    fn enable_from_snapshot(
        &self,
        snapshot: &OsProxySnapshot,
        our_port: u16,
    ) -> Result<EnableSystemProxyOutcome, SystemProxyError> {
        match snapshot.classify(our_port) {
            SystemProxyState::Off | SystemProxyState::Ours { .. } => {
                self.backend.set("127.0.0.1", our_port, BYPASS_DOMAINS)?;
                Ok(EnableSystemProxyOutcome::Enabled(SystemProxyState::Ours {
                    port: our_port,
                }))
            }
            SystemProxyState::OtherApp { endpoint } => {
                if let Some((conflict_ep, kind)) = self.find_blocking_conflict(snapshot, our_port) {
                    return Ok(EnableSystemProxyOutcome::Conflict {
                        endpoint: conflict_ep,
                        kind,
                    });
                }
                self.backend.set("127.0.0.1", our_port, BYPASS_DOMAINS)?;
                Ok(EnableSystemProxyOutcome::ReplacedStale {
                    state: SystemProxyState::Ours { port: our_port },
                    stale_endpoint: endpoint,
                })
            }
        }
    }

    fn find_blocking_conflict(
        &self,
        snapshot: &OsProxySnapshot,
        our_port: u16,
    ) -> Option<(String, SystemProxyConflictKind)> {
        if snapshot.auto_config {
            return Some((
                PAC_AUTO_CONFIG_ENDPOINT.into(),
                SystemProxyConflictKind::PacAutoConfig,
            ));
        }

        let foreign = snapshot.foreign_endpoints(our_port);
        for ep in &foreign {
            if !is_loopback_host(&ep.host) {
                return Some((
                    format_host_port(&ep.host, ep.port),
                    SystemProxyConflictKind::RemoteProxy,
                ));
            }
        }

        let mut probed = HashSet::new();
        for ep in foreign {
            let key = (ep.host.trim().to_ascii_lowercase(), ep.port);
            if !probed.insert(key) {
                continue;
            }
            if ep.port != 0 && self.backend.is_loopback_endpoint_alive(&ep.host, ep.port) {
                return Some((
                    format_host_port(&ep.host, ep.port),
                    SystemProxyConflictKind::ActiveLocalProxy,
                ));
            }
        }

        None
    }
}

#[derive(Default, Debug)]
pub struct MacSystemProxy;

impl MacSystemProxy {
    fn enabled_network_services() -> Result<Vec<String>, SystemProxyError> {
        let out = Command::new("networksetup")
            .arg("-listallnetworkservices")
            .output()
            .map_err(|e| SystemProxyError::Command(e.to_string()))?;
        if !out.status.success() {
            return Err(SystemProxyError::Command(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        let services = String::from_utf8_lossy(&out.stdout)
            .lines()
            .skip(1)
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('*'))
            .map(String::from)
            .collect();
        Ok(services)
    }

    fn run_networksetup(args: &[String]) -> Result<(), SystemProxyError> {
        let out = Command::new("networksetup")
            .args(args)
            .output()
            .map_err(|e| SystemProxyError::Command(e.to_string()))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(SystemProxyError::Command(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ))
        }
    }

    fn build_set_commands(svc: &str, host: &str, port: u16, bypass: &[&str]) -> Vec<Vec<String>> {
        let port_s = port.to_string();
        let mut bypass_args = vec!["-setproxybypassdomains".to_string(), svc.to_string()];
        bypass_args.extend(bypass.iter().map(|d| (*d).to_string()));
        vec![
            // Disable PAC Auto-Config first so `scutil --proxy` stops reporting PAC after takeover.
            vec![
                "-setautoproxystate".to_string(),
                svc.to_string(),
                "off".to_string(),
            ],
            vec![
                "-setwebproxy".to_string(),
                svc.to_string(),
                host.to_string(),
                port_s.clone(),
            ],
            vec![
                "-setsecurewebproxy".to_string(),
                svc.to_string(),
                host.to_string(),
                port_s.clone(),
            ],
            vec![
                "-setsocksfirewallproxy".to_string(),
                svc.to_string(),
                host.to_string(),
                port_s,
            ],
            bypass_args,
        ]
    }

    fn build_clear_commands(svc: &str) -> Vec<Vec<String>> {
        vec![
            vec![
                "-setwebproxystate".to_string(),
                svc.to_string(),
                "off".to_string(),
            ],
            vec![
                "-setsecurewebproxystate".to_string(),
                svc.to_string(),
                "off".to_string(),
            ],
            vec![
                "-setsocksfirewallproxystate".to_string(),
                svc.to_string(),
                "off".to_string(),
            ],
        ]
    }
}

impl SystemProxyBackend for MacSystemProxy {
    fn current(&self) -> Result<OsProxySnapshot, SystemProxyError> {
        if !cfg!(target_os = "macos") {
            return Ok(OsProxySnapshot::default());
        }
        let out = Command::new("scutil")
            .arg("--proxy")
            .output()
            .map_err(|e| SystemProxyError::Command(e.to_string()))?;
        if !out.status.success() {
            return Err(SystemProxyError::Command(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        Ok(parse_scutil_proxy(&String::from_utf8_lossy(&out.stdout)))
    }

    fn set(&self, host: &str, port: u16, bypass: &[&str]) -> Result<(), SystemProxyError> {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        for svc in Self::enabled_network_services()? {
            for cmd in Self::build_set_commands(&svc, host, port, bypass) {
                Self::run_networksetup(&cmd)?;
            }
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        for svc in Self::enabled_network_services()? {
            for cmd in Self::build_clear_commands(&svc) {
                Self::run_networksetup(&cmd)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use std::net::TcpListener;
    use std::sync::Mutex;

    use super::*;

    struct FakeBackend {
        snapshot: Mutex<OsProxySnapshot>,
        alive_loopback: HashSet<(String, u16)>,
    }

    impl FakeBackend {
        fn new(snapshot: OsProxySnapshot, alive_loopback: Vec<(&str, u16)>) -> Self {
            Self {
                snapshot: Mutex::new(snapshot),
                alive_loopback: alive_loopback
                    .into_iter()
                    .map(|(h, p)| (h.to_ascii_lowercase(), p))
                    .collect(),
            }
        }

        fn snapshot(&self) -> OsProxySnapshot {
            self.snapshot.lock().expect("lock snapshot").clone()
        }

        fn set_snapshot(&self, next: OsProxySnapshot) {
            *self.snapshot.lock().expect("lock snapshot") = next;
        }
    }

    impl SystemProxyBackend for FakeBackend {
        fn current(&self) -> Result<OsProxySnapshot, SystemProxyError> {
            Ok(self.snapshot())
        }

        fn set(&self, host: &str, port: u16, _bypass: &[&str]) -> Result<(), SystemProxyError> {
            let ep = ProxyEndpoint {
                enabled: true,
                host: host.into(),
                port,
            };
            self.set_snapshot(OsProxySnapshot {
                http: ep.clone(),
                https: ep.clone(),
                socks: ep,
                auto_config: false,
            });
            Ok(())
        }

        fn clear(&self) -> Result<(), SystemProxyError> {
            self.set_snapshot(OsProxySnapshot::default());
            Ok(())
        }

        fn is_loopback_endpoint_alive(&self, host: &str, port: u16) -> bool {
            self.alive_loopback
                .contains(&(host.trim().to_ascii_lowercase(), port))
        }
    }

    #[test]
    fn enables_follows_port_and_clears_own_proxy() {
        let svc = SystemProxyService::new(FakeBackend::new(OsProxySnapshot::default(), vec![]));
        assert_eq!(svc.inspect(17890).unwrap(), SystemProxyState::Off);
        assert_eq!(
            svc.enable(17890).unwrap(),
            EnableSystemProxyOutcome::Enabled(SystemProxyState::Ours { port: 17890 })
        );
        let snap = svc.backend.snapshot();
        assert_eq!(snap.http.host, "127.0.0.1");
        assert_eq!(snap.http.port, 17890);
        assert_eq!(snap.https.port, 17890);
        assert_eq!(snap.socks.port, 17890);
        assert!(!snap.auto_config);

        assert_eq!(
            svc.follow_port(17890, 17891).unwrap(),
            SystemProxyState::Ours { port: 17891 }
        );
        assert_eq!(svc.disable_if_ours(17891).unwrap(), SystemProxyState::Off);
    }

    #[test]
    fn dead_loopback_leftover_is_automatically_replaced_on_enable_and_toggle() {
        let scutil_stale = r#"
<dictionary> {
  HTTPEnable : 1
  HTTPPort : 7890
  HTTPProxy : 127.0.0.1
  HTTPSEnable : 1
  HTTPSPort : 7890
  HTTPSProxy : 127.0.0.1
  SOCKSEnable : 1
  SOCKSPort : 7890
  SOCKSProxy : 127.0.0.1
}
"#;
        let parsed = parse_scutil_proxy(scutil_stale);
        let svc = SystemProxyService::new(FakeBackend::new(parsed, vec![]));

        assert_eq!(
            svc.inspect(17890).unwrap(),
            SystemProxyState::OtherApp {
                endpoint: "127.0.0.1:7890".into()
            }
        );

        assert_eq!(
            svc.toggle(17890).unwrap(),
            ToggleSystemProxyOutcome::ReplacedStale {
                state: SystemProxyState::Ours { port: 17890 },
                stale_endpoint: "127.0.0.1:7890".into(),
            }
        );
        let snap = svc.backend.snapshot();
        assert!(snap.http.enabled && snap.http.host == "127.0.0.1" && snap.http.port == 17890);
        assert!(snap.https.enabled && snap.https.host == "127.0.0.1" && snap.https.port == 17890);
        assert!(snap.socks.enabled && snap.socks.host == "127.0.0.1" && snap.socks.port == 17890);
        assert!(!snap.auto_config);
        assert_eq!(
            svc.inspect(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );
    }

    #[test]
    fn active_local_proxy_reports_conflict_until_explicit_force_takeover() {
        let scutil_active = r#"
<dictionary> {
  HTTPEnable : 1
  HTTPPort : 7897
  HTTPProxy : 127.0.0.1
}
"#;
        let parsed = parse_scutil_proxy(scutil_active);
        let svc = SystemProxyService::new(FakeBackend::new(parsed, vec![("127.0.0.1", 7897)]));

        assert_eq!(
            svc.enable(17890).unwrap(),
            EnableSystemProxyOutcome::Conflict {
                endpoint: "127.0.0.1:7897".into(),
                kind: SystemProxyConflictKind::ActiveLocalProxy,
            }
        );
        // Must leave the active proxy untouched before confirmation.
        assert_eq!(svc.backend.snapshot().http.port, 7897);

        // disable_if_ours and follow_port must never disturb another app's proxy.
        assert_eq!(
            svc.disable_if_ours(17890).unwrap(),
            SystemProxyState::OtherApp {
                endpoint: "127.0.0.1:7897".into()
            }
        );
        assert_eq!(
            svc.follow_port(17890, 17891).unwrap(),
            SystemProxyState::OtherApp {
                endpoint: "127.0.0.1:7897".into()
            }
        );
        assert_eq!(svc.backend.snapshot().http.port, 7897);

        // Explicit confirmation forces takeover.
        assert_eq!(
            svc.force_takeover(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );
        let snap = svc.backend.snapshot();
        assert_eq!(snap.http.host, "127.0.0.1");
        assert_eq!(snap.http.port, 17890);
        assert_eq!(snap.https.port, 17890);
        assert_eq!(snap.socks.port, 17890);
        assert!(!snap.auto_config);
        assert_eq!(
            svc.inspect(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );

        // Turning off later clears cleanly to Off without restoring the old app's proxy.
        assert_eq!(svc.disable_if_ours(17890).unwrap(), SystemProxyState::Off);
        assert_eq!(svc.inspect(17890).unwrap(), SystemProxyState::Off);
    }

    #[test]
    fn mixed_dead_http_and_active_https_still_requires_confirmation() {
        let snap = OsProxySnapshot {
            http: ProxyEndpoint {
                enabled: true,
                host: "127.0.0.1".into(),
                port: 7890,
            },
            https: ProxyEndpoint {
                enabled: true,
                host: "127.0.0.1".into(),
                port: 7897,
            },
            socks: ProxyEndpoint::default(),
            auto_config: false,
        };
        let svc = SystemProxyService::new(FakeBackend::new(snap, vec![("127.0.0.1", 7897)]));

        assert_eq!(
            svc.enable(17890).unwrap(),
            EnableSystemProxyOutcome::Conflict {
                endpoint: "127.0.0.1:7897".into(),
                kind: SystemProxyConflictKind::ActiveLocalProxy,
            }
        );
    }

    #[test]
    fn remote_proxy_always_requires_confirmation_and_force_takeover_succeeds() {
        let snap = OsProxySnapshot {
            http: ProxyEndpoint {
                enabled: true,
                host: "10.0.0.5".into(),
                port: 8080,
            },
            ..OsProxySnapshot::default()
        };
        let svc = SystemProxyService::new(FakeBackend::new(snap, vec![]));

        assert_eq!(
            svc.enable(17890).unwrap(),
            EnableSystemProxyOutcome::Conflict {
                endpoint: "10.0.0.5:8080".into(),
                kind: SystemProxyConflictKind::RemoteProxy,
            }
        );
        assert_eq!(svc.backend.snapshot().http.host, "10.0.0.5");

        assert_eq!(
            svc.force_takeover(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );
        assert_eq!(
            svc.inspect(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );
    }

    #[test]
    fn pac_auto_config_requires_confirmation_and_force_takeover_clears_pac_flag() {
        let scutil_pac = r#"
<dictionary> {
  ProxyAutoConfigEnable : 1
  ProxyAutoConfigURLString : http://127.0.0.1:9999/proxy.pac
  HTTPEnable : 1
  HTTPPort : 17890
  HTTPProxy : 127.0.0.1
}
"#;
        let parsed = parse_scutil_proxy(scutil_pac);
        assert!(parsed.auto_config);
        let svc = SystemProxyService::new(FakeBackend::new(parsed, vec![]));

        assert_eq!(
            svc.inspect(17890).unwrap(),
            SystemProxyState::OtherApp {
                endpoint: PAC_AUTO_CONFIG_ENDPOINT.into()
            }
        );
        assert_eq!(
            svc.enable(17890).unwrap(),
            EnableSystemProxyOutcome::Conflict {
                endpoint: PAC_AUTO_CONFIG_ENDPOINT.into(),
                kind: SystemProxyConflictKind::PacAutoConfig,
            }
        );
        // follow_port and disable_if_ours must not touch PAC Auto-Config.
        assert_eq!(
            svc.follow_port(17890, 17891).unwrap(),
            SystemProxyState::OtherApp {
                endpoint: PAC_AUTO_CONFIG_ENDPOINT.into()
            }
        );
        assert_eq!(
            svc.disable_if_ours(17890).unwrap(),
            SystemProxyState::OtherApp {
                endpoint: PAC_AUTO_CONFIG_ENDPOINT.into()
            }
        );
        assert!(svc.backend.snapshot().auto_config);

        assert_eq!(
            svc.force_takeover(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );
        let after = svc.backend.snapshot();
        assert!(
            !after.auto_config,
            "PAC auto_config must be cleared on takeover"
        );
        assert!(after.http.enabled && after.http.host == "127.0.0.1" && after.http.port == 17890);
        assert!(
            after.https.enabled && after.https.host == "127.0.0.1" && after.https.port == 17890
        );
        assert!(
            after.socks.enabled && after.socks.host == "127.0.0.1" && after.socks.port == 17890
        );
        assert_eq!(
            svc.inspect(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );
    }

    #[test]
    fn takeover_followed_by_external_hijack_never_clears_new_owners_proxy() {
        let svc = SystemProxyService::new(FakeBackend::new(OsProxySnapshot::default(), vec![]));
        assert_eq!(
            svc.force_takeover(17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );

        // Simulate another app taking over after Meowoo took control.
        svc.backend.set_snapshot(OsProxySnapshot {
            http: ProxyEndpoint {
                enabled: true,
                host: "127.0.0.1".into(),
                port: 8888,
            },
            ..OsProxySnapshot::default()
        });

        // Quit/disable must NOT wipe the other app's proxy.
        assert_eq!(
            svc.disable_if_ours(17890).unwrap(),
            SystemProxyState::OtherApp {
                endpoint: "127.0.0.1:8888".into()
            }
        );
        assert_eq!(svc.backend.snapshot().http.port, 8888);
    }

    #[test]
    fn mac_set_commands_disable_pac_and_configure_all_proxy_protocols() {
        let cmds = MacSystemProxy::build_set_commands("Wi-Fi", "127.0.0.1", 17890, BYPASS_DOMAINS);
        assert_eq!(cmds[0], vec!["-setautoproxystate", "Wi-Fi", "off"]);
        assert_eq!(cmds[1], vec!["-setwebproxy", "Wi-Fi", "127.0.0.1", "17890"]);
        assert_eq!(
            cmds[2],
            vec!["-setsecurewebproxy", "Wi-Fi", "127.0.0.1", "17890"]
        );
        assert_eq!(
            cmds[3],
            vec!["-setsocksfirewallproxy", "Wi-Fi", "127.0.0.1", "17890"]
        );
        assert_eq!(cmds[4][0], "-setproxybypassdomains");
        assert_eq!(cmds[4][1], "Wi-Fi");
        assert!(cmds[4].iter().any(|a| a == "127.0.0.1"));
    }

    #[test]
    fn mixed_dead_http_and_remote_https_still_requires_confirmation() {
        let snap = OsProxySnapshot {
            http: ProxyEndpoint {
                enabled: true,
                host: "127.0.0.1".into(),
                port: 7890,
            },
            https: ProxyEndpoint {
                enabled: true,
                host: "10.0.0.8".into(),
                port: 8080,
            },
            socks: ProxyEndpoint::default(),
            auto_config: false,
        };
        let svc = SystemProxyService::new(FakeBackend::new(snap, vec![]));

        assert_eq!(
            svc.enable(17890).unwrap(),
            EnableSystemProxyOutcome::Conflict {
                endpoint: "10.0.0.8:8080".into(),
                kind: SystemProxyConflictKind::RemoteProxy,
            }
        );
    }

    #[test]
    fn loopback_host_classification_and_real_loopback_probe_work() {
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("LOCALHOST"));
        assert!(is_loopback_host("::1"));
        assert!(is_loopback_host("[::1]"));
        assert!(!is_loopback_host("10.0.0.1"));
        assert!(!is_loopback_host("proxy.example.com"));
        assert!(!is_loopback_host(""));

        // Concurrent tests spawn subprocesses whose brief XNU `posix_spawn` fd-table copy can keep
        // a dropped listener's kernel refcount alive for a few milliseconds until `FD_CLOEXEC` runs.
        let wait_closed = |host: &str, p: u16| {
            let deadline = std::time::Instant::now() + Duration::from_millis(500);
            while probe_loopback_endpoint_alive(host, p, Duration::from_millis(120)) {
                if std::time::Instant::now() >= deadline {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            true
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind ephemeral loopback");
        let port = listener.local_addr().expect("local addr").port();
        assert!(probe_loopback_endpoint_alive(
            "127.0.0.1",
            port,
            Duration::from_millis(120)
        ));
        assert!(probe_loopback_endpoint_alive(
            "localhost",
            port,
            Duration::from_millis(120)
        ));
        drop(listener);
        assert!(wait_closed("127.0.0.1", port));
        assert!(wait_closed("localhost", port));
        assert!(!probe_loopback_endpoint_alive(
            "127.0.0.1",
            0,
            Duration::from_millis(120)
        ));
        // Non-loopback host must fail closed (true) so it can never be silently overwritten.
        assert!(probe_loopback_endpoint_alive(
            "10.0.0.5",
            8080,
            Duration::from_millis(120)
        ));
        if let Ok(v6_listener) = TcpListener::bind(("::1", 0)) {
            let v6_port = v6_listener.local_addr().expect("v6 local addr").port();
            assert!(probe_loopback_endpoint_alive(
                "[::1]",
                v6_port,
                Duration::from_millis(120)
            ));
            drop(v6_listener);
            assert!(wait_closed("::1", v6_port));
        }
    }
}
