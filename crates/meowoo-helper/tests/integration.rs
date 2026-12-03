//! Isolated real-process integration tests for `meowoo-helper`.
//!
//! Spawns the real compiled `meowoo-helper` binary with temporary `--socket`, `--root`, `--core`,
//! and `--allow-uid` arguments — never touching `/Library/LaunchDaemons` or `/var/run/meowoo-helper.sock`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[cfg(unix)]
mod unix_integration {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    use meowoo_core_client::{ControlEndpoint, CoreClient};
    use meowoo_core_manager::paths::AppDirs;
    use meowoo_core_manager::{CoreStore, build_runtime_config, compute_sha256_hex};
    use meowoo_helper_proto::{HelperRequest, HelperResponse, PROTOCOL_VERSION};
    use meowoo_model::{AppSettings, OutboundMode, Port};
    use meowoo_platform::helper::{HelperClient, HelperClientError, current_effective_uid};
    use serde_json::Value;

    const HELPER_BIN: &str = env!("CARGO_BIN_EXE_meowoo-helper");

    struct HelperProcessGuard {
        child: Child,
        socket_path: PathBuf,
    }

    impl HelperProcessGuard {
        fn spawn(
            socket_path: PathBuf,
            root_dir: &Path,
            core_bin: Option<&Path>,
            allow_uid: u32,
        ) -> Self {
            let mut cmd = Command::new(HELPER_BIN);
            cmd.arg("--socket")
                .arg(&socket_path)
                .arg("--root")
                .arg(root_dir)
                .arg("--allow-uid")
                .arg(allow_uid.to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if let Some(core) = core_bin {
                cmd.arg("--core").arg(core);
            }
            let child = cmd.spawn().expect("spawn real meowoo-helper binary");
            Self { child, socket_path }
        }

        async fn wait_socket_ready(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if self.socket_path.exists() {
                    return;
                }
                if let Ok(Some(status)) = self.child.try_wait() {
                    panic!("meowoo-helper exited early with status {status}");
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            panic!(
                "timed out waiting for meowoo-helper socket {}",
                self.socket_path.display()
            );
        }

        fn send_sigterm(&self) {
            let pid = self.child.id();
            let _ = Command::new("/bin/kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }

        fn wait_exit_within(&mut self, timeout: Duration) -> std::process::ExitStatus {
            let deadline = Instant::now() + timeout;
            while Instant::now() < deadline {
                if let Ok(Some(status)) = self.child.try_wait() {
                    return status;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            let _ = self.child.kill();
            panic!("meowoo-helper did not exit gracefully within {timeout:?}");
        }
    }

    impl Drop for HelperProcessGuard {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = fs::remove_file(&self.socket_path);
        }
    }

    fn pick_free_port() -> Port {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind ephemeral port");
        let port = listener.local_addr().expect("local addr").port();
        drop(listener);
        Port::try_new(port).expect("port >= 1024")
    }

    fn write_stub_core_wrapper(dir: &Path, marker_file: &Path) -> PathBuf {
        let current_exe = std::env::current_exe().expect("current test exe");
        let wrapper = dir.join("stub-meow");
        let script = format!(
            "#!/bin/sh\n\
if [ \"$1\" = \"-v\" ]; then\n\
  echo 'Meow Meta 0.30.0'\n\
  exit 0\n\
fi\n\
export MEOWOO_STUB_CORE_MODE=1\n\
export MEOWOO_STUB_MARKER='{}'\n\
i=0\n\
for a in \"$@\"; do\n\
  eval \"export MEOWOO_STUB_ARG_$i=\\$a\"\n\
  i=$((i + 1))\n\
done\n\
export MEOWOO_STUB_ARGC=\"$i\"\n\
exec '{}' --exact unix_integration::stub_core_entrypoint --nocapture\n",
            marker_file.display(),
            current_exe.display()
        );
        fs::write(&wrapper, script).expect("write stub wrapper");
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).expect("chmod stub");
        wrapper
    }

    /// Dual-purpose test function: returns immediately during normal `cargo test`, and acts as an
    /// isolated HTTP-over-Unix-socket fake `meow` core when spawned via `write_stub_core_wrapper`.
    #[test]
    fn stub_core_entrypoint() {
        if std::env::var_os("MEOWOO_STUB_CORE_MODE").is_none() {
            return;
        }
        let argc: usize = std::env::var("MEOWOO_STUB_ARGC")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut args = Vec::with_capacity(argc);
        for i in 0..argc {
            if let Ok(v) = std::env::var(format!("MEOWOO_STUB_ARG_{i}")) {
                args.push(v);
            }
        }
        let mut is_test = false;
        let mut config_path: Option<PathBuf> = None;
        let mut ctl_sock: Option<PathBuf> = None;
        let mut idx = 0;
        while idx < args.len() {
            match args[idx].as_str() {
                "-t" => {
                    is_test = true;
                    idx += 1;
                }
                "-f" => {
                    config_path = args.get(idx + 1).map(PathBuf::from);
                    idx += 2;
                }
                "--ext-ctl-unix" => {
                    ctl_sock = args.get(idx + 1).map(PathBuf::from);
                    idx += 2;
                }
                "-d" | "--secret-file" => {
                    idx += 2;
                }
                _ => {
                    idx += 1;
                }
            }
        }

        let cfg_file = config_path.expect("stub core requires -f <config>");
        let raw_yaml = fs::read_to_string(&cfg_file).expect("read config yaml");
        let parsed: Value = match serde_saphyr::from_str(&raw_yaml) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("invalid yaml: {e}");
                std::process::exit(1);
            }
        };
        if is_test {
            std::process::exit(0);
        }

        let mixed_port = parsed["mixed-port"].as_u64().unwrap_or(0) as u16;
        let initial_tun = parsed
            .get("tun")
            .and_then(|t| t.get("enable"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let sock_path = ctl_sock.expect("stub core requires --ext-ctl-unix");
        let marker_file =
            PathBuf::from(std::env::var("MEOWOO_STUB_MARKER").expect("MEOWOO_STUB_MARKER env"));

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("stub tokio runtime");
        rt.block_on(async move {
            use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
            let _tcp = if mixed_port > 0 {
                Some(
                    tokio::net::TcpListener::bind(("127.0.0.1", mixed_port))
                        .await
                        .expect("bind stub mixed-port"),
                )
            } else {
                None
            };
            let _ = fs::remove_file(&sock_path);
            let unix = tokio::net::UnixListener::bind(&sock_path).expect("bind stub control sock");
            let tun_enabled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(initial_tun));
            let mut sigterm =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("install sigterm handler");

            loop {
                tokio::select! {
                    _ = sigterm.recv() => {
                        let _ = fs::write(&marker_file, b"sigterm_graceful");
                        let _ = fs::remove_file(&sock_path);
                        break;
                    }
                    accepted = unix.accept() => {
                        let Ok((mut stream, _)) = accepted else {
                            continue;
                        };
                        let tun_flag = std::sync::Arc::clone(&tun_enabled);
                        tokio::spawn(async move {
                            let mut buf = vec![0u8; 64 * 1024];
                            let Ok(n) = stream.read(&mut buf).await else {
                                return;
                            };
                            if n == 0 {
                                return;
                            }
                            let req = String::from_utf8_lossy(&buf[..n]);
                            let first_line = req.lines().next().unwrap_or("");
                            let (status, body) = if first_line.starts_with("GET /version ") {
                                (
                                    "200 OK",
                                    r#"{"version":"0.30.0","meta":true}"#.to_string(),
                                )
                            } else if first_line.starts_with("GET /configs ") {
                                let tun_on = tun_flag.load(std::sync::atomic::Ordering::Acquire);
                                (
                                    "200 OK",
                                    format!(
                                        r#"{{"mode":"rule","log-level":"info","mixed-port":{mixed_port},"tun-enable":{tun_on}}}"#
                                    ),
                                )
                            } else if first_line.starts_with("PUT /configs") {
                                if let Some((_, raw_body)) = req.split_once("\r\n\r\n")
                                    && let Ok(json_body) = serde_json::from_str::<Value>(raw_body)
                                    && let Some(b64) = json_body["payload"].as_str()
                                {
                                    let decoded = decode_base64_for_stub(b64);
                                    if let Ok(yaml_str) = String::from_utf8(decoded)
                                        && let Ok(doc) = serde_saphyr::from_str::<Value>(&yaml_str)
                                    {
                                        let next_tun = doc
                                            .get("tun")
                                            .and_then(|t| t.get("enable"))
                                            .and_then(Value::as_bool)
                                            .unwrap_or(false);
                                        tun_flag.store(next_tun, std::sync::atomic::Ordering::Release);
                                    }
                                }
                                ("204 No Content", String::new())
                            } else {
                                ("404 Not Found", r#"{"message":"not found"}"#.to_string())
                            };
                            let resp = format!(
                                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            let _ = stream.write_all(resp.as_bytes()).await;
                            let _ = stream.flush().await;
                        });
                    }
                }
            }
        });
        std::process::exit(0);
    }

    fn decode_base64_for_stub(input: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let mut acc: u32 = 0;
        let mut bits: u8 = 0;
        for b in input.bytes() {
            let val = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' | b'\r' | b'\n' | b' ' => continue,
                _ => continue,
            };
            acc = (acc << 6) | u32::from(val);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push(((acc >> bits) & 0xFF) as u8);
            }
        }
        out
    }

    #[tokio::test]
    async fn real_helper_rejects_unauthorized_peer_uid() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let my_uid = current_effective_uid().expect("current uid");
        if my_uid == 0 {
            return;
        }
        let other_uid = my_uid.saturating_add(1);
        let sock = tmp.path().join("helper-unauth.sock");
        let mut guard =
            HelperProcessGuard::spawn(sock.clone(), &tmp.path().join("root"), None, other_uid);
        guard.wait_socket_ready().await;

        let client = HelperClient::new(sock);
        let err = client
            .ping()
            .await
            .expect_err("unauthorized UID must be rejected");
        assert!(
            matches!(err, HelperClientError::Remote { ref code, .. } if code == "unauthorized"),
            "expected unauthorized error, got {err:?}"
        );

        guard.send_sigterm();
        let status = guard.wait_exit_within(Duration::from_secs(5));
        assert!(status.success());
    }

    #[tokio::test]
    async fn real_helper_enforces_security_boundaries_version_mismatch_hot_tun_reload_and_sigterm()
    {
        let tmp = tempfile::tempdir().expect("tempdir");
        let my_uid = current_effective_uid().expect("current uid");
        let helper_root = tmp.path().join("helper-root");

        let marker = tmp.path().join("sigterm.marker");
        let stub_core = write_stub_core_wrapper(tmp.path(), &marker);
        let sock = tmp.path().join("helper.sock");
        let mut guard =
            HelperProcessGuard::spawn(sock.clone(), &helper_root, Some(&stub_core), my_uid);
        guard.wait_socket_ready().await;

        let client = HelperClient::new(sock.clone());

        // 1. Ping & Status succeed when authorized and advertise helper-owned runtime paths
        let status = client.ping().await.expect("ping");
        assert_eq!(status.protocol_version, PROTOCOL_VERSION);
        assert!(!status.core_running);
        assert!(!status.tun_enabled);
        let helper_ctl_sock = PathBuf::from(
            status
                .control_socket_path
                .clone()
                .expect("helper must advertise root-owned control_socket_path"),
        );
        let helper_secret_path = PathBuf::from(
            status
                .secret_file_path
                .clone()
                .expect("helper must advertise root-owned secret_file_path"),
        );
        assert!(
            helper_ctl_sock.starts_with(helper_root.join("run")),
            "control socket must live under helper-owned run/ dir: {}",
            helper_ctl_sock.display()
        );
        assert!(
            helper_secret_path.starts_with(helper_root.join("run")),
            "secret file must live under helper-owned run/ dir: {}",
            helper_secret_path.display()
        );

        // 2. Protocol version mismatch returns HelperResponse::VersionMismatch
        let mismatch = client
            .send_with_version(PROTOCOL_VERSION + 1, HelperRequest::Ping)
            .await
            .expect("version mismatch response");
        assert_eq!(
            mismatch,
            HelperResponse::VersionMismatch {
                installed: PROTOCOL_VERSION,
                expected: PROTOCOL_VERSION + 1,
            }
        );

        // 3. Low version, symlink archive, AND caller-crafted trojan archive with self-computed SHA-256
        // must all be rejected WITHOUT ever unpacking or executing the payload.
        let low_ver_err = client
            .install_core_archive(
                "0.29.0".into(),
                Path::new("/nonexistent.tar.gz"),
                "00".into(),
                None,
            )
            .await
            .expect_err("low version rejected");
        assert!(
            matches!(low_ver_err, HelperClientError::Remote { ref code, .. } if code == "version_floor")
        );

        let real_archive = tmp.path().join("real.tar.gz");
        fs::write(&real_archive, b"archive").expect("write real archive");
        let sym_archive = tmp.path().join("sym.tar.gz");
        std::os::unix::fs::symlink(&real_archive, &sym_archive).expect("symlink archive");
        let sym_err = client
            .install_core_archive(
                "0.30.0".into(),
                &sym_archive,
                compute_sha256_hex(b"archive"),
                None,
            )
            .await
            .expect_err("symlink archive rejected");
        assert!(
            matches!(sym_err, HelperClientError::Remote { ref code, .. } if code == "unsafe_archive")
        );

        let pwn_stage = tmp.path().join("pwn-stage");
        fs::create_dir_all(&pwn_stage).expect("pwn stage");
        let pwn_marker = tmp.path().join("pwn-executed.marker");
        let pwn_bin = pwn_stage.join("meow");
        fs::write(
            &pwn_bin,
            format!(
                "#!/bin/sh\necho pwned > '{}'\necho 'Meow Meta 0.30.9'\n",
                pwn_marker.display()
            ),
        )
        .expect("write trojan script");
        fs::set_permissions(&pwn_bin, fs::Permissions::from_mode(0o755)).expect("chmod trojan");
        let pwn_archive = tmp.path().join("pwn.tar.gz");
        let tar_status = Command::new("/usr/bin/tar")
            .args([
                "-czf",
                &pwn_archive.to_string_lossy(),
                "-C",
                &pwn_stage.to_string_lossy(),
                "meow",
            ])
            .status()
            .expect("pack pwn.tar.gz");
        assert!(tar_status.success());
        let pwn_bytes = fs::read(&pwn_archive).expect("read pwn archive");
        let pwn_err = client
            .install_core_archive(
                "0.30.9".into(),
                &pwn_archive,
                compute_sha256_hex(&pwn_bytes),
                None,
            )
            .await
            .expect_err("caller-crafted archive must fail closed");
        assert!(
            matches!(pwn_err, HelperClientError::Remote { ref code, .. } if code == "untrusted_archive_origin"),
            "expected untrusted_archive_origin, got {pwn_err:?}"
        );
        assert!(
            !pwn_marker.exists(),
            "helper MUST NEVER execute an unverified caller archive payload"
        );

        // 4. Illegal configs rejected (public LAN, custom listeners, external-controller, privileged port,
        // non-loopback/privileged dns.listen, absolute/traversal provider paths, tun flag mismatch)
        for bad_cfg in [
            "allow-lan: true\nlan-allowed-ips:\n  - 0.0.0.0/0\n",
            "listeners:\n  - name: evil\n    type: mixed\n    port: 9999\n",
            "external-controller: 0.0.0.0:9090\n",
            "mixed-port: 80\n",
            "dns:\n  enable: true\n  listen: 0.0.0.0:53\n",
            "dns:\n  enable: true\n  listen: 127.0.0.1:53\n",
            "proxy-providers:\n  evil:\n    type: file\n    path: /etc/passwd\n",
            "rule-providers:\n  evil:\n    type: http\n    path: ../../etc/hosts\n",
        ] {
            let err = client
                .apply_core(bad_cfg.into(), false)
                .await
                .expect_err("illegal config must be rejected");
            assert!(
                matches!(err, HelperClientError::Remote { ref code, .. } if code == "config_policy_rejected"),
                "expected config_policy_rejected for {bad_cfg:?}, got {err:?}"
            );
        }

        let port = pick_free_port();
        let settings = AppSettings {
            mixed_port: port,
            ..AppSettings::default()
        };
        let yaml_tun_off =
            build_runtime_config(&settings, OutboundMode::Rule, false, None).unwrap();
        let yaml_tun_on = build_runtime_config(&settings, OutboundMode::Rule, true, None).unwrap();

        // Requesting tun_enabled=true with YAML lacking tun.enable=true must be rejected.
        let mismatch_flag = client
            .apply_core(yaml_tun_off.clone(), true)
            .await
            .expect_err("tun_enabled flag mismatch must be rejected");
        assert!(
            matches!(mismatch_flag, HelperClientError::Remote { ref code, .. } if code == "config_policy_rejected")
        );

        // 5. Initial ApplyCore (TUN off) spawns core using helper-owned run/ socket & secret
        let st_off = client
            .apply_core(yaml_tun_off.clone(), false)
            .await
            .expect("initial ApplyCore (TUN off)");
        assert!(st_off.core_running);
        assert!(!st_off.tun_enabled);
        let initial_pid = st_off.core_pid.expect("core pid");
        assert!(
            helper_ctl_sock.exists(),
            "helper-owned controller.sock must exist"
        );
        assert!(
            helper_secret_path.exists(),
            "helper-owned secret must exist"
        );
        assert!(
            tokio::net::TcpStream::connect(("127.0.0.1", port.get()))
                .await
                .is_ok(),
            "mixed port should be accepting connections"
        );

        // 6. Toggle TUN ON via ApplyCore -> hot-reloads with IDENTICAL PID and unbroken mixed-port!
        let st_on = client
            .apply_core(yaml_tun_on, true)
            .await
            .expect("hot reload TUN ON");
        assert!(st_on.core_running);
        assert!(st_on.tun_enabled);
        assert_eq!(
            st_on.core_pid,
            Some(initial_pid),
            "enabling TUN under helper must hot-reload without restarting core PID"
        );
        assert!(
            tokio::net::TcpStream::connect(("127.0.0.1", port.get()))
                .await
                .is_ok(),
            "mixed port must stay open during TUN ON hot reload"
        );

        // 7. Toggle TUN OFF via ApplyCore -> hot-reloads back to OFF with IDENTICAL PID!
        let st_back_off = client
            .apply_core(yaml_tun_off, false)
            .await
            .expect("hot reload TUN OFF");
        assert!(st_back_off.core_running);
        assert!(!st_back_off.tun_enabled);
        assert_eq!(
            st_back_off.core_pid,
            Some(initial_pid),
            "disabling TUN under helper must hot-reload without restarting core PID"
        );

        // 8. SIGTERM to meowoo-helper gracefully SIGTERMs core (letting meow restore routes/DNS) and cleans socket
        guard.send_sigterm();
        let exit = guard.wait_exit_within(Duration::from_secs(6));
        assert!(exit.success(), "meowoo-helper should exit 0 on SIGTERM");
        assert_eq!(
            fs::read_to_string(&marker).expect("sigterm marker"),
            "sigterm_graceful",
            "core must receive graceful SIGTERM when helper shuts down"
        );
        assert!(!sock.exists(), "helper socket must be cleaned up on exit");
        assert!(
            !helper_ctl_sock.exists(),
            "helper-owned core control socket must be cleaned up on graceful shutdown"
        );
    }

    #[tokio::test]
    async fn real_helper_supervises_real_meow_hot_reloads_and_stops_cleanly() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let app_dirs = AppDirs::from_root(tmp.path().join("app"));
        let Ok(raw_meow) = CoreStore::new(app_dirs, None).resolve_binary() else {
            eprintln!("skipping real meow helper test: no meow binary installed");
            return;
        };
        // Production install copies core via `cp -L` into a non-symlink regular file; resolve any
        // Homebrew symlink here since hardened `resolve_trusted_core` refuses symlink `--core`.
        let real_meow = fs::canonicalize(&raw_meow).expect("canonicalize real meow binary");

        let my_uid = current_effective_uid().expect("current uid");
        let sock = tmp.path().join("real-helper.sock");
        let mut guard = HelperProcessGuard::spawn(
            sock.clone(),
            &tmp.path().join("helper-root"),
            Some(&real_meow),
            my_uid,
        );
        guard.wait_socket_ready().await;

        let port = pick_free_port();
        let settings = AppSettings {
            mixed_port: port,
            ..AppSettings::default()
        };
        let yaml_rule = build_runtime_config(&settings, OutboundMode::Rule, false, None).unwrap();
        let yaml_global =
            build_runtime_config(&settings, OutboundMode::Global, false, None).unwrap();

        let helper = HelperClient::new(sock.clone());
        let st1 = helper
            .apply_core(yaml_rule, false)
            .await
            .expect("spawn real meow under helper");
        assert!(st1.core_running);
        let pid1 = st1.core_pid.expect("real meow pid");
        let ctl_sock = PathBuf::from(
            st1.control_socket_path
                .as_deref()
                .expect("control_socket_path"),
        );
        let secret = fs::read_to_string(st1.secret_file_path.as_deref().expect("secret_file_path"))
            .expect("read helper-owned secret")
            .trim()
            .to_string();

        let core_client = CoreClient::new(ControlEndpoint::Unix(ctl_sock.clone()), Some(secret));
        let cfg1 = core_client.configs().await.expect("GET /configs");
        assert_eq!(cfg1.mixed_port, port.get());

        // Hot-reload mode change via helper preserves PID and port
        let st2 = helper
            .apply_core(yaml_global, false)
            .await
            .expect("hot reload real meow via helper");
        assert_eq!(st2.core_pid, Some(pid1));
        let cfg2 = core_client
            .configs()
            .await
            .expect("GET /configs after reload");
        assert_eq!(cfg2.mode.to_ascii_lowercase(), "global");

        // Attempting to enable TUN without root utun privileges must fail cleanly without
        // crashing or restarting the running real `meow` process.
        let yaml_tun = build_runtime_config(&settings, OutboundMode::Global, true, None).unwrap();
        let tun_res = helper.apply_core(yaml_tun, true).await;
        if let Err(err) = tun_res {
            assert!(
                matches!(err, HelperClientError::Remote { .. }),
                "expected structured remote error when unprivileged utun open fails, got {err:?}"
            );
        }
        let st_after_tun = helper.status().await.expect("status after tun attempt");
        assert!(st_after_tun.core_running);
        assert_eq!(
            st_after_tun.core_pid,
            Some(pid1),
            "unprivileged TUN failure must not kill or restart the running meow process"
        );

        // StopCore gracefully terminates real meow and cleans helper-owned controller.sock
        let stopped = helper.stop_core().await.expect("StopCore");
        assert!(!stopped.core_running);
        assert!(stopped.core_pid.is_none());
        assert!(!ctl_sock.exists());

        guard.send_sigterm();
        let exit = guard.wait_exit_within(Duration::from_secs(6));
        assert!(exit.success());
        assert!(!sock.exists());
    }
}
