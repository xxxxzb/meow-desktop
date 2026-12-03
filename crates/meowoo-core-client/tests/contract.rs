//! Contract integration tests against the real `meow` core binary over Unix domain socket.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
mod unix_contract {
    use std::path::{Path, PathBuf};
    use std::process::Stdio;
    use std::time::Duration;

    use meowoo_core_client::{ControlEndpoint, CoreClient};
    use meowoo_model::{LogLevel, OutboundMode};
    use tokio::process::{Child, Command};
    use tokio::sync::mpsc;

    fn find_meow_binary() -> Option<PathBuf> {
        let env_override = std::env::var_os("MEOWOO_CORE_BINARY")
            .filter(|v| !v.to_string_lossy().trim().is_empty())
            .or_else(|| {
                std::env::var_os("MEOW_CORE_BINARY")
                    .filter(|v| !v.to_string_lossy().trim().is_empty())
            });
        if let Some(p) = env_override {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
        if let Some(path_env) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_env) {
                let pb = dir.join("meow");
                if pb.is_file() {
                    return Some(pb);
                }
            }
        }
        for candidate in [
            "/opt/homebrew/bin/meow",
            "/usr/local/bin/meow",
            "/usr/bin/meow",
        ] {
            let pb = PathBuf::from(candidate);
            if pb.is_file() {
                return Some(pb);
            }
        }
        None
    }

    fn free_loopback_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }

    struct ChildGuard(Child);

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.0.start_kill();
        }
    }

    async fn wait_for_socket(path: &Path, client: &CoreClient) {
        for _ in 0..50 {
            if path.exists() && client.version().await.is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("meow core did not come up on {}", path.display());
    }

    #[tokio::test]
    async fn real_meow_core_unix_socket_rest_and_websocket_contract() {
        let Some(binary) = find_meow_binary() else {
            eprintln!("skipping contract test: no meow binary installed");
            return;
        };

        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let sock = tmp.path().join("controller.sock");
        let secret_file = tmp.path().join("secret");
        let secret = "contract-test-secret-0123456789";
        std::fs::write(&secret_file, secret).unwrap();

        let mixed_port = free_loopback_port();
        let config_path = tmp.path().join("config.yaml");
        let yaml = format!(
            r#"mixed-port: {mixed_port}
mode: rule
log-level: info
allow-lan: false
ipv6: false
dns:
  enable: true
  enhanced-mode: fake-ip
  fake-ip-range: 198.18.0.1/16
  nameserver:
    - 1.1.1.1
hosts:
  contract.test: 203.0.113.42
proxies: []
proxy-groups:
  - name: 节点选择
    type: select
    proxies:
      - DIRECT
  - name: Auto - Best
    type: select
    proxies:
      - DIRECT
rules:
  - DOMAIN,example.com,DIRECT
  - MATCH,节点选择
"#
        );
        std::fs::write(&config_path, &yaml).unwrap();

        // 1. Validate `-t` config test
        let test_out = Command::new(&binary)
            .arg("-t")
            .arg("-d")
            .arg(&home)
            .arg("-f")
            .arg(&config_path)
            .output()
            .await
            .unwrap();
        assert!(
            test_out.status.success(),
            "meow -t failed: {}",
            String::from_utf8_lossy(&test_out.stderr)
        );

        // 2. Spawn live core on unix socket with secret file
        let child = Command::new(&binary)
            .arg("-d")
            .arg(&home)
            .arg("-f")
            .arg(&config_path)
            .arg("--ext-ctl-unix")
            .arg(&sock)
            .arg("--secret-file")
            .arg(&secret_file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let _guard = ChildGuard(child);

        let client = CoreClient::new(ControlEndpoint::Unix(sock.clone()), Some(secret.into()));
        wait_for_socket(&sock, &client).await;

        // 3. Unauthorized client must be rejected (401)
        let unauth = CoreClient::new(ControlEndpoint::Unix(sock.clone()), Some("wrong".into()));
        assert!(unauth.version().await.is_err());

        // 4. REST contract checks
        let version = client.version().await.unwrap();
        assert!(version.meta);
        assert!(version.version.contains("0.30"));

        let proxies = client.proxies().await.unwrap();
        assert!(proxies.proxies.contains_key("节点选择"));
        client.select_proxy("节点选择", "DIRECT").await.unwrap();
        client.select_proxy("Auto - Best", "DIRECT").await.unwrap();

        let rules = client.rules().await.unwrap();
        assert_eq!(rules.rules.len(), 2);
        client.set_rule_disabled(0, true).await.unwrap();
        let rules_after = client.rules().await.unwrap();
        assert!(rules_after.rules[0].extra.disabled);

        client
            .append_rule("DOMAIN,test.invalid,DIRECT")
            .await
            .unwrap();
        let rules_appended = client.rules().await.unwrap();
        assert_eq!(rules_appended.rules.len(), 3);
        client.reorder_rule(2, 0).await.unwrap();

        let _providers = client.rule_providers().await.unwrap();
        let _stats = client.statistics().await.unwrap();
        let cfg = client.configs().await.unwrap();
        assert_eq!(cfg.mixed_port, mixed_port);
        assert_eq!(OutboundMode::parse_lenient(&cfg.mode), OutboundMode::Rule);

        client.set_mode(OutboundMode::Global).await.unwrap();
        let cfg2 = client.configs().await.unwrap();
        assert_eq!(
            OutboundMode::parse_lenient(&cfg2.mode),
            OutboundMode::Global
        );
        client.set_mode(OutboundMode::Rule).await.unwrap();

        let dns_ans = client.dns_query("contract.test").await.unwrap();
        assert_eq!(dns_ans.name, "contract.test");
        assert_eq!(dns_ans.answer.as_deref(), Some("203.0.113.42"));
        assert!(!dns_ans.is_fake_ip);
        let _dns_list = client.dns_results(None, 32).await.unwrap();
        client.flush_dns_cache().await.unwrap();
        client.flush_fakeip_cache().await.unwrap();

        let (caps, dns_stats) = client.probe_capabilities().await;
        assert!(caps.statistics);
        assert!(caps.dns_results);
        assert!(caps.rules_disable);
        assert!(!caps.dns_cache_stats);
        assert!(dns_stats.is_none());

        // 5. WebSocket streams over Unix socket (/traffic, /memory, /connections, /logs)
        let (traffic_tx, mut traffic_rx) = mpsc::channel(8);
        let _h_traffic = client.spawn_traffic_stream(traffic_tx);
        let sample = tokio::time::timeout(Duration::from_secs(5), traffic_rx.recv())
            .await
            .expect("traffic frame timeout")
            .expect("traffic channel closed");
        let _ = (sample.up, sample.down);

        let (mem_tx, mut mem_rx) = mpsc::channel(8);
        let _h_mem = client.spawn_memory_stream(mem_tx);
        let _mem = tokio::time::timeout(Duration::from_secs(5), mem_rx.recv())
            .await
            .expect("memory frame timeout")
            .expect("memory channel closed");

        let (conn_tx, mut conn_rx) = mpsc::channel(8);
        let _h_conn = client.spawn_connections_stream(250, conn_tx);
        let _conns = tokio::time::timeout(Duration::from_secs(5), conn_rx.recv())
            .await
            .expect("connections frame timeout")
            .expect("connections channel closed");

        let (log_tx, mut log_rx) = mpsc::channel(16);
        let _h_log = client.spawn_logs_stream(LogLevel::Info, log_tx);
        // Trigger a log line via mode switch
        tokio::time::sleep(Duration::from_millis(150)).await;
        client.set_mode(OutboundMode::Direct).await.unwrap();
        let _log = tokio::time::timeout(Duration::from_secs(5), log_rx.recv())
            .await
            .expect("log frame timeout")
            .expect("log channel closed");
    }
}
