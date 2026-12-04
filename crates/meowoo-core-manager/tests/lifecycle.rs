//! Integration test covering config generation -> `-t` check -> spawn -> health check -> stop.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
mod lifecycle_tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use meowoo_core_client::{ControlEndpoint, CoreClient};
    use meowoo_core_manager::paths::{AppDirs, atomic_write_private};
    use meowoo_core_manager::process::{
        ManagedCore, ensure_secret_file, health_check, validate_config, validate_version,
    };
    use meowoo_core_manager::{CoreStore, build_runtime_config};
    use meowoo_model::{AppSettings, OutboundMode, Port};

    fn free_port() -> Port {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        Port::try_new(l.local_addr().unwrap().port()).unwrap()
    }

    #[tokio::test]
    async fn generated_config_validates_spawns_and_health_checks_real_meow() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        dirs.ensure_layout().unwrap();

        let store = CoreStore::new(dirs.clone(), None);
        let Ok(binary) = store.resolve_binary() else {
            eprintln!("skipping lifecycle test: no meow binary installed");
            return;
        };

        let ver = validate_version(&binary).await.unwrap();
        assert!(ver.major == 0 && ver.minor >= 30);

        let mixed_port = free_port();
        let settings = AppSettings {
            mixed_port,
            ..AppSettings::default()
        };
        let yaml = build_runtime_config(&settings, OutboundMode::Rule, false, None).unwrap();
        atomic_write_private(&dirs.config_yaml, yaml.as_bytes()).unwrap();

        validate_config(&binary, &dirs.home_dir, &dirs.config_yaml)
            .await
            .unwrap();

        let secret = ensure_secret_file(&dirs).unwrap();
        assert!(!secret.is_empty());

        let mut core = ManagedCore::spawn(&binary, &dirs).unwrap();
        assert!(core.pid().is_some());
        assert!(dirs.pid_file.exists());

        let client = CoreClient::new(
            ControlEndpoint::Unix(dirs.control_sock.clone()),
            Some(secret),
        );
        let live_ver = health_check(&client, mixed_port.get(), Duration::from_secs(5))
            .await
            .unwrap();
        assert!(live_ver.contains("0.30"));

        core.stop_gracefully().await;
        assert!(!dirs.control_sock.exists());
        assert!(!dirs.pid_file.exists());
    }

    #[tokio::test]
    async fn generated_tun_config_passes_real_meow_validation() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        dirs.ensure_layout().unwrap();

        let store = CoreStore::new(dirs.clone(), None);
        let Ok(binary) = store.resolve_binary() else {
            eprintln!("skipping tun config validation test: no meow binary installed");
            return;
        };

        let settings = AppSettings {
            mixed_port: free_port(),
            ..AppSettings::default()
        };
        let tun_yaml = build_runtime_config(&settings, OutboundMode::Rule, true, None).unwrap();
        atomic_write_private(&dirs.config_yaml, tun_yaml.as_bytes()).unwrap();

        validate_config(&binary, &dirs.home_dir, &dirs.config_yaml)
            .await
            .expect("generated TUN config must pass real `meow -t` validation");
    }

    #[tokio::test]
    async fn subscription_dns_and_hosts_preserve_and_override_pass_real_meow() {
        use meowoo_model::DnsConfigStrategy;

        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        dirs.ensure_layout().unwrap();

        let store = CoreStore::new(dirs.clone(), None);
        let Ok(binary) = store.resolve_binary() else {
            eprintln!("skipping subscription DNS/hosts lifecycle test: no meow binary installed");
            return;
        };

        let dns_port = free_port();
        let sub_yaml = format!(
            r#"
hosts:
  edge-alias.example.test: edge-origin.example.test
  static.example.test: 198.51.100.10
dns:
  enable: true
  ipv6: true
  use-hosts: true
  listen: 127.0.0.1:{dns_port}
  enhanced-mode: fake-ip
  fake-ip-range: 198.18.0.1/16
  fake-ip-filter:
    - "*.lan"
    - "*.local"
    - "services.example.test"
  default-nameserver:
    - 223.5.5.5
    - 119.29.29.29
  proxy-server-nameserver:
    - udp://127.0.0.1:{dns_port}
  nameserver:
    - https://223.5.5.5/dns-query
  nftset:
    cn: inet#table#set
proxies:
  - name: "流量：10.5G / 100G"
    type: direct
proxy-groups:
  - name: 节点选择
    type: select
    proxies:
      - "流量：10.5G / 100G"
      - DIRECT
rules:
  - MATCH,节点选择
"#
        );

        let mixed_port = free_port();
        let sub_settings = AppSettings {
            mixed_port,
            dns_strategy: DnsConfigStrategy::Subscription,
            ipv6: false,
            ..AppSettings::default()
        };
        let preserved_yaml =
            build_runtime_config(&sub_settings, OutboundMode::Rule, false, Some(&sub_yaml))
                .unwrap();
        let parsed: serde_json::Value = serde_saphyr::from_str(&preserved_yaml).unwrap();
        assert_eq!(parsed["ipv6"], false);
        assert_eq!(parsed["dns"]["ipv6"], false);
        assert_eq!(parsed["dns"]["use-hosts"], true);
        assert_eq!(parsed["dns"]["listen"], format!("127.0.0.1:{dns_port}"));
        assert!(parsed["dns"].get("nftset").is_none());
        assert_eq!(
            parsed["hosts"]["edge-alias.example.test"],
            "edge-origin.example.test"
        );

        atomic_write_private(&dirs.config_yaml, preserved_yaml.as_bytes()).unwrap();
        validate_config(&binary, &dirs.home_dir, &dirs.config_yaml)
            .await
            .expect("subscription-preserved DNS/hosts config must pass real `meow -t`");

        let secret = ensure_secret_file(&dirs).unwrap();
        let mut core = ManagedCore::spawn(&binary, &dirs).unwrap();
        let client = CoreClient::new(
            ControlEndpoint::Unix(dirs.control_sock.clone()),
            Some(secret),
        );
        health_check(&client, mixed_port.get(), Duration::from_secs(5))
            .await
            .expect("real meow should run cleanly with preserved subscription DNS & hosts");
        core.stop_gracefully().await;

        let override_settings = AppSettings {
            mixed_port: free_port(),
            dns_strategy: DnsConfigStrategy::Override,
            ipv6: true,
            ..AppSettings::default()
        };
        let override_yaml = build_runtime_config(
            &override_settings,
            OutboundMode::Rule,
            false,
            Some(&sub_yaml),
        )
        .unwrap();
        let override_parsed: serde_json::Value = serde_saphyr::from_str(&override_yaml).unwrap();
        assert_eq!(override_parsed["ipv6"], true);
        assert_eq!(override_parsed["dns"]["ipv6"], true);
        assert!(override_parsed.get("hosts").is_none());
        assert!(override_parsed["dns"].get("listen").is_none());
        atomic_write_private(&dirs.config_yaml, override_yaml.as_bytes()).unwrap();
        validate_config(&binary, &dirs.home_dir, &dirs.config_yaml)
            .await
            .expect("override DNS config with ipv6=true must pass real `meow -t`");
    }

    #[tokio::test]
    async fn rule_overlay_config_validates_spawns_and_replays_disabled_on_real_meow() {
        use meowoo_core_manager::{extract_base_rules, resolve_runtime_rules};
        use meowoo_model::{RulePlacement, RuleRef};

        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        dirs.ensure_layout().unwrap();

        let store = CoreStore::new(dirs.clone(), None);
        let Ok(binary) = store.resolve_binary() else {
            eprintln!("skipping rule overlay lifecycle test: no meow binary installed");
            return;
        };

        let sub_yaml = r#"
proxies: []
proxy-groups:
  - name: 节点选择
    type: select
    proxies:
      - DIRECT
rules:
  - DOMAIN-SUFFIX,alpha.test,DIRECT
  - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve
  - MATCH,节点选择
"#;
        let base_rules = extract_base_rules(Some(sub_yaml)).unwrap();
        let mixed_port = free_port();
        let mut settings = AppSettings {
            mixed_port,
            active_subscription_id: Some("sub-overlay".into()),
            ..AppSettings::default()
        };
        {
            let ov = settings.active_rule_overlay_mut();
            ov.record_append("DOMAIN-SUFFIX,pinned.test,节点选择");
            ov.record_move(
                RuleRef::new("DOMAIN-SUFFIX,pinned.test,节点选择", 0),
                RulePlacement::Top,
                &base_rules,
            );
            ov.set_disabled(RuleRef::new("DOMAIN-SUFFIX,pinned.test,节点选择", 0), true);
            ov.set_disabled(
                RuleRef::new("IP-CIDR,10.0.0.0/8,DIRECT,no-resolve", 0),
                true,
            );
        }

        let yaml =
            build_runtime_config(&settings, OutboundMode::Rule, false, Some(sub_yaml)).unwrap();
        atomic_write_private(&dirs.config_yaml, yaml.as_bytes()).unwrap();
        validate_config(&binary, &dirs.home_dir, &dirs.config_yaml)
            .await
            .expect("rule overlay config must pass real `meow -t`");

        let secret = ensure_secret_file(&dirs).unwrap();
        let mut core = ManagedCore::spawn(&binary, &dirs).unwrap();
        let client = CoreClient::new(
            ControlEndpoint::Unix(dirs.control_sock.clone()),
            Some(secret),
        );
        health_check(&client, mixed_port.get(), Duration::from_secs(5))
            .await
            .unwrap();

        let live_before = client.rules().await.unwrap();
        let resolved =
            resolve_runtime_rules(Some(sub_yaml), settings.active_rule_overlay()).unwrap();
        let disabled_indices: Vec<(usize, bool)> = resolved
            .live_disabled_indices(&live_before.rules)
            .into_iter()
            .map(|idx| (idx, true))
            .collect();
        assert_eq!(disabled_indices, vec![(0, true), (2, true)]);
        client.set_rules_disabled(&disabled_indices).await.unwrap();

        let live_after = client.rules().await.unwrap();
        let summary: Vec<(&str, &str, bool)> = live_after
            .rules
            .iter()
            .map(|r| (r.payload.as_str(), r.proxy.as_str(), r.extra.disabled))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("pinned.test", "节点选择", true),
                ("alpha.test", "DIRECT", false),
                ("10.0.0.0/8", "DIRECT", true),
                ("", "节点选择", false),
            ]
        );

        core.stop_gracefully().await;
    }

    #[tokio::test]
    async fn aligns_and_replays_disabled_ipcidr6_geoip_mixed_case_and_logic_rules_with_skipped_line_on_real_meow()
     {
        use meowoo_core_manager::resolve_runtime_rules;
        use meowoo_model::RuleRef;

        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        dirs.ensure_layout().unwrap();

        let store = CoreStore::new(dirs.clone(), None);
        let Ok(binary) = store.resolve_binary() else {
            eprintln!("skipping real meow alignment lifecycle test: no meow binary installed");
            return;
        };

        // Includes `FINAL,节点选择` which `meow` warns and skips, forcing subsequence alignment.
        let sub_yaml = r#"
proxies: []
proxy-groups:
  - name: 节点选择
    type: select
    proxies:
      - DIRECT
rules:
  - FINAL,节点选择
  - IP-CIDR6,2001:0db8:0000::1/32,DIRECT,no-resolve
  - GEOIP,cn,DIRECT
  - DOMAIN-SUFFIX,Sub.Example.COM,DIRECT
  - AND,((DOMAIN-SUFFIX,Google.COM),(DST-PORT,443)),DIRECT
  - OR,((DOMAIN,A.Test),(NOT,((DOMAIN,B.Test)))),DIRECT
  - NOT,((GEOIP,cn)),DIRECT
  - MATCH,节点选择
"#;
        let mixed_port = free_port();
        let mut settings = AppSettings {
            mixed_port,
            active_subscription_id: Some("sub-align".into()),
            ..AppSettings::default()
        };
        let to_disable = [
            "IP-CIDR6,2001:0db8:0000::1/32,DIRECT,no-resolve",
            "GEOIP,cn,DIRECT",
            "DOMAIN-SUFFIX,Sub.Example.COM,DIRECT",
            "AND,((DOMAIN-SUFFIX,Google.COM),(DST-PORT,443)),DIRECT",
            "OR,((DOMAIN,A.Test),(NOT,((DOMAIN,B.Test)))),DIRECT",
            "NOT,((GEOIP,cn)),DIRECT",
        ];
        {
            let ov = settings.active_rule_overlay_mut();
            for rule in to_disable {
                ov.set_disabled(RuleRef::new(rule, 0), true);
            }
        }

        let yaml =
            build_runtime_config(&settings, OutboundMode::Rule, false, Some(sub_yaml)).unwrap();
        atomic_write_private(&dirs.config_yaml, yaml.as_bytes()).unwrap();
        validate_config(&binary, &dirs.home_dir, &dirs.config_yaml)
            .await
            .unwrap();

        let secret = ensure_secret_file(&dirs).unwrap();
        let mut core = ManagedCore::spawn(&binary, &dirs).unwrap();
        let client = CoreClient::new(
            ControlEndpoint::Unix(dirs.control_sock.clone()),
            Some(secret),
        );
        health_check(&client, mixed_port.get(), Duration::from_secs(5))
            .await
            .unwrap();

        let live_before = client.rules().await.unwrap();
        assert_eq!(
            live_before.rules.len(),
            7,
            "meow drops FINAL and loads the 7 valid rules"
        );

        let resolved =
            resolve_runtime_rules(Some(sub_yaml), settings.active_rule_overlay()).unwrap();
        assert_eq!(resolved.entries.len(), 8);

        let disabled_indices: Vec<(usize, bool)> = resolved
            .live_disabled_indices(&live_before.rules)
            .into_iter()
            .map(|idx| (idx, true))
            .collect();
        assert_eq!(
            disabled_indices,
            vec![
                (0, true),
                (1, true),
                (2, true),
                (3, true),
                (4, true),
                (5, true)
            ]
        );
        client.set_rules_disabled(&disabled_indices).await.unwrap();

        let live_after = client.rules().await.unwrap();
        let flags: Vec<bool> = live_after.rules.iter().map(|r| r.extra.disabled).collect();
        assert_eq!(flags, vec![true, true, true, true, true, true, false]);

        core.stop_gracefully().await;
    }

    #[test]
    fn bundled_binary_resolution_prefers_current_pointer_over_bundled() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        dirs.ensure_layout().unwrap();

        let bundled = tmp.path().join("bundled-meow");
        std::fs::write(&bundled, b"bundled").unwrap();
        let store = CoreStore::new(dirs.clone(), Some(bundled.clone()));
        assert_eq!(store.resolve_binary().unwrap(), bundled);

        let v_dir = dirs.cores_dir.join("0.30.1");
        std::fs::create_dir_all(&v_dir).unwrap();
        let upgraded: PathBuf = v_dir.join("meow");
        std::fs::write(&upgraded, b"upgraded").unwrap();
        store.commit_version("0.30.1", "abc").unwrap();
        assert_eq!(store.resolve_binary().unwrap(), upgraded);
    }
}
