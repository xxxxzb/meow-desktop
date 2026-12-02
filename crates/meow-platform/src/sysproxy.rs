//! Safe system proxy controller: refuses to overwrite another app's proxy, and only clears
//! proxies pointing at Meow's own loopback port.

use std::collections::HashMap;
use std::process::Command;

use meow_desktop_model::SystemProxyState;
use thiserror::Error;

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
    #[error("system proxy is already controlled by another app ({0})")]
    HeldByOtherApp(String),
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
        let is_ours = |ep: &ProxyEndpoint| {
            ep.enabled
                && matches!(ep.host.as_str(), "127.0.0.1" | "localhost")
                && ep.port == our_port
        };
        let foreign = |ep: &ProxyEndpoint| {
            if ep.enabled && !is_ours(ep) {
                Some(format!("{}:{}", ep.host, ep.port))
            } else {
                None
            }
        };

        if self.auto_config {
            return SystemProxyState::OtherApp {
                endpoint: "PAC Auto-Config".into(),
            };
        }
        if let Some(other) = foreign(&self.http)
            .or_else(|| foreign(&self.https))
            .or_else(|| foreign(&self.socks))
        {
            return SystemProxyState::OtherApp { endpoint: other };
        }
        if is_ours(&self.http) || is_ours(&self.https) || is_ours(&self.socks) {
            SystemProxyState::Ours { port: our_port }
        } else {
            SystemProxyState::Off
        }
    }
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

pub trait SystemProxyBackend: Send + Sync {
    fn current(&self) -> Result<OsProxySnapshot, SystemProxyError>;
    fn set(&self, host: &str, port: u16, bypass: &[&str]) -> Result<(), SystemProxyError>;
    fn clear(&self) -> Result<(), SystemProxyError>;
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

    pub fn enable(&self, our_port: u16) -> Result<SystemProxyState, SystemProxyError> {
        let state = self.inspect(our_port)?;
        if let SystemProxyState::OtherApp { endpoint } = state {
            return Err(SystemProxyError::HeldByOtherApp(endpoint));
        }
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

    fn run_networksetup(args: &[&str]) -> Result<(), SystemProxyError> {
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
        let port_s = port.to_string();
        for svc in Self::enabled_network_services()? {
            Self::run_networksetup(&["-setwebproxy", &svc, host, &port_s])?;
            Self::run_networksetup(&["-setsecurewebproxy", &svc, host, &port_s])?;
            Self::run_networksetup(&["-setsocksfirewallproxy", &svc, host, &port_s])?;
            let mut bypass_args = vec!["-setproxybypassdomains", &svc];
            bypass_args.extend_from_slice(bypass);
            Self::run_networksetup(&bypass_args)?;
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        for svc in Self::enabled_network_services()? {
            Self::run_networksetup(&["-setwebproxystate", &svc, "off"])?;
            Self::run_networksetup(&["-setsecurewebproxystate", &svc, "off"])?;
            Self::run_networksetup(&["-setsocksfirewallproxystate", &svc, "off"])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct FakeBackend(Mutex<OsProxySnapshot>);

    impl SystemProxyBackend for FakeBackend {
        fn current(&self) -> Result<OsProxySnapshot, SystemProxyError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn set(&self, host: &str, port: u16, _bypass: &[&str]) -> Result<(), SystemProxyError> {
            let ep = ProxyEndpoint {
                enabled: true,
                host: host.into(),
                port,
            };
            *self.0.lock().unwrap() = OsProxySnapshot {
                http: ep.clone(),
                https: ep.clone(),
                socks: ep,
                auto_config: false,
            };
            Ok(())
        }
        fn clear(&self) -> Result<(), SystemProxyError> {
            *self.0.lock().unwrap() = OsProxySnapshot::default();
            Ok(())
        }
    }

    #[test]
    fn refuses_to_overwrite_or_clear_another_apps_proxy() {
        let scutil_other = r#"
<dictionary> {
  HTTPEnable : 1
  HTTPPort : 7897
  HTTPProxy : 127.0.0.1
}
"#;
        let parsed = parse_scutil_proxy(scutil_other);
        let svc = SystemProxyService::new(FakeBackend(Mutex::new(parsed)));

        assert!(matches!(
            svc.enable(7890),
            Err(SystemProxyError::HeldByOtherApp(ref ep)) if ep == "127.0.0.1:7897"
        ));
        // disable_if_ours must leave the other app's proxy untouched
        let after = svc.disable_if_ours(7890).unwrap();
        assert!(matches!(after, SystemProxyState::OtherApp { .. }));
        assert_eq!(svc.backend.current().unwrap().http.port, 7897);
    }

    #[test]
    fn enables_follows_port_and_clears_own_proxy() {
        let svc = SystemProxyService::new(FakeBackend(Mutex::new(OsProxySnapshot::default())));
        assert_eq!(
            svc.enable(7890).unwrap(),
            SystemProxyState::Ours { port: 7890 }
        );
        assert_eq!(
            svc.follow_port(7890, 17890).unwrap(),
            SystemProxyState::Ours { port: 17890 }
        );
        assert_eq!(svc.disable_if_ours(17890).unwrap(), SystemProxyState::Off);
    }
}
