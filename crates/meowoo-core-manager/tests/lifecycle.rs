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
