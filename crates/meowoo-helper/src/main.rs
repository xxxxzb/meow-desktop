//! Privileged helper daemon (`meowoo-helper`) for TUN mode.
//!
//! Security boundary:
//! - Never executes a caller-supplied binary path; only accepts a `.tar.gz` release archive,
//!   copies it with symlink checks, verifies SHA-256 and version floor, extracts safely,
//!   and validates `-v` and `-t` before launching.
//! - Rejects `allow-lan: true` unless every `lan-allowed-ips` CIDR belongs to `ALLOWED_LAN_SOURCES`,
//!   and rejects custom `listeners:` entries so a root core never binds arbitrary interfaces.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use meowoo_core_manager::paths::{AppDirs, atomic_write_private};
use meowoo_core_manager::process::{ManagedCore, validate_config, validate_version};
use meowoo_core_manager::{CoreStore, compute_sha256_hex};
use meowoo_helper_proto::{
    ALLOWED_LAN_SOURCES, HelperRequest, HelperResponse, HelperStatus, PROTOCOL_VERSION,
    decode_request,
};
use meowoo_model::{CompatibilityStatus, CoreVersion};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::sync::Mutex;
use tracing::{info, warn};

pub struct HelperDaemon {
    dirs: AppDirs,
    store: CoreStore,
    core: Option<ManagedCore>,
    tun_enabled: bool,
    core_version: Option<String>,
    restart_count: u64,
    gave_up: bool,
}

impl HelperDaemon {
    #[must_use]
    pub fn new(root: PathBuf, bundled_core: Option<PathBuf>) -> Self {
        let dirs = AppDirs::from_root(root);
        let store = CoreStore::new(dirs.clone(), bundled_core);
        Self {
            dirs,
            store,
            core: None,
            tun_enabled: false,
            core_version: None,
            restart_count: 0,
            gave_up: false,
        }
    }

    #[must_use]
    pub fn status(&mut self) -> HelperStatus {
        let running = match &mut self.core {
            Some(c) => c.try_wait().ok().flatten().is_none(),
            None => false,
        };
        HelperStatus {
            protocol_version: PROTOCOL_VERSION,
            core_running: running,
            core_version: self.core_version.clone(),
            core_pid: self.core.as_ref().and_then(ManagedCore::pid),
            tun_enabled: self.tun_enabled && running,
            restart_count: self.restart_count,
            gave_up: self.gave_up,
        }
    }

    pub async fn handle(&mut self, request: HelperRequest) -> HelperResponse {
        match request {
            HelperRequest::Ping | HelperRequest::Status => HelperResponse::Ok {
                status: self.status(),
            },
            HelperRequest::InstallCoreArchive {
                version,
                archive_path,
                expected_sha256,
                proxy_port: _,
            } => {
                self.install_archive(&version, Path::new(&archive_path), &expected_sha256)
                    .await
            }
            HelperRequest::ApplyCore {
                config_yaml,
                tun_enabled,
                control_socket_path,
                secret_file_path,
                home_dir,
            } => {
                self.apply_core(
                    &config_yaml,
                    tun_enabled,
                    Path::new(&control_socket_path),
                    Path::new(&secret_file_path),
                    Path::new(&home_dir),
                )
                .await
            }
            HelperRequest::StopCore => {
                if let Some(mut c) = self.core.take() {
                    c.stop_gracefully().await;
                }
                self.tun_enabled = false;
                HelperResponse::Ok {
                    status: self.status(),
                }
            }
        }
    }

    async fn install_archive(
        &mut self,
        version: &str,
        archive_path: &Path,
        expected_sha256: &str,
    ) -> HelperResponse {
        let Ok(parsed_ver) = version.parse::<CoreVersion>() else {
            return err("invalid_version", format!("invalid version: {version}"));
        };
        if parsed_ver.compatibility() == CompatibilityStatus::BelowMinimum {
            return err(
                "version_floor",
                format!("refused version {version}: below bundled floor"),
            );
        }

        // Plain-file read: never follow symlinks owned by unprivileged users.
        let bytes = match read_plain_file(archive_path) {
            Ok(b) => b,
            Err(e) => return err("unsafe_archive", e),
        };
        let actual_sha = compute_sha256_hex(&bytes);
        if !actual_sha.eq_ignore_ascii_case(expected_sha256.trim()) {
            return err(
                "checksum_mismatch",
                format!("SHA-256 mismatch: expected {expected_sha256}, got {actual_sha}"),
            );
        }

        let archive_name = archive_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("meow.tar.gz");
        let staged =
            match self
                .store
                .stage_verified_archive(version, archive_name, &bytes, expected_sha256)
            {
                Ok(p) => p,
                Err(e) => return err("stage_failed", e.to_string()),
            };

        // Verify the unpacked binary reports the expected version via `-v`.
        match validate_version(&staged).await {
            Ok(reported) if reported == parsed_ver => {}
            Ok(reported) => {
                return err(
                    "version_mismatch",
                    format!("archive reported {reported}, expected {parsed_ver}"),
                );
            }
            Err(e) => return err("version_check_failed", e.to_string()),
        }

        if let Err(e) = self.store.commit_version(version, &actual_sha) {
            return err("commit_failed", e.to_string());
        }
        self.core_version = Some(version.to_string());
        HelperResponse::Ok {
            status: self.status(),
        }
    }

    async fn apply_core(
        &mut self,
        config_yaml: &str,
        tun_enabled: bool,
        control_socket_path: &Path,
        secret_file_path: &Path,
        home_dir: &Path,
    ) -> HelperResponse {
        if let Err(msg) = verify_privileged_config(config_yaml) {
            return err("config_policy_rejected", msg);
        }
        if let Err(e) = self.dirs.ensure_layout() {
            return err("layout_failed", e.to_string());
        }
        if let Err(e) = atomic_write_private(&self.dirs.config_yaml, config_yaml.as_bytes()) {
            return err("write_config_failed", e.to_string());
        }

        let binary = match self.store.resolve_binary() {
            Ok(b) => b,
            Err(e) => return err("core_missing", e.to_string()),
        };
        if let Err(e) = validate_config(&binary, home_dir, &self.dirs.config_yaml).await {
            return err("config_invalid", e.to_string());
        }

        if let Some(mut old) = self.core.take() {
            old.stop_gracefully().await;
        }

        let mut run_dirs = self.dirs.clone();
        run_dirs.home_dir = home_dir.to_path_buf();
        run_dirs.control_sock = control_socket_path.to_path_buf();
        run_dirs.secret_file = secret_file_path.to_path_buf();

        match ManagedCore::spawn(&binary, &run_dirs) {
            Ok(child) => {
                self.core = Some(child);
                self.tun_enabled = tun_enabled;
                if let Ok(v) = validate_version(&binary).await {
                    self.core_version = Some(v.to_string());
                }
                HelperResponse::Ok {
                    status: self.status(),
                }
            }
            Err(e) => err("spawn_failed", e.to_string()),
        }
    }
}

fn read_plain_file(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("stat {}: {e}", path.display()))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(format!("refused non-regular file {}", path.display()));
    }
    fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))
}

/// Enforces the privileged root boundary on any config the helper runs.
pub fn verify_privileged_config(config_yaml: &str) -> Result<(), String> {
    let parsed: Value =
        serde_saphyr::from_str(config_yaml).map_err(|e| format!("YAML parse error: {e}"))?;
    let Some(map) = parsed.as_object() else {
        return Err("config must be a mapping".into());
    };
    if let Some(listeners) = map.get("listeners").and_then(Value::as_array)
        && !listeners.is_empty()
    {
        return Err("custom listeners are forbidden under privileged helper".into());
    }
    if map
        .get("allow-lan")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let Some(allowed) = map.get("lan-allowed-ips").and_then(Value::as_array) else {
            return Err("allow-lan requires explicit lan-allowed-ips allowlist".into());
        };
        if allowed.is_empty() {
            return Err("lan-allowed-ips must not be empty when allow-lan is enabled".into());
        }
        for item in allowed {
            let Some(cidr) = item.as_str() else {
                return Err("lan-allowed-ips entries must be strings".into());
            };
            if !ALLOWED_LAN_SOURCES.contains(&cidr) {
                return Err(format!(
                    "CIDR '{cidr}' is outside the helper's permitted private LAN ranges"
                ));
            }
        }
    }
    Ok(())
}

fn err(code: &str, message: String) -> HelperResponse {
    HelperResponse::Error {
        code: code.to_string(),
        message,
    }
}

#[cfg(unix)]
async fn serve_unix(socket_path: PathBuf, daemon: Arc<Mutex<HelperDaemon>>) -> std::io::Result<()> {
    let _ = fs::remove_file(&socket_path);
    let listener = tokio::net::UnixListener::bind(&socket_path)?;
    info!(socket = %socket_path.display(), "meowoo-helper listening");

    loop {
        let (stream, _) = listener.accept().await?;
        let daemon = Arc::clone(&daemon);
        tokio::spawn(async move {
            let (read_half, mut write_half) = stream.into_split();
            let mut reader = BufReader::new(read_half);
            let mut line = String::new();
            while let Ok(n) = reader.read_line(&mut line).await {
                if n == 0 {
                    break;
                }
                let resp = match decode_request(line.as_bytes()) {
                    Ok(req) => daemon.lock().await.handle(req).await,
                    Err(meowoo_helper_proto::ProtoError::VersionMismatch {
                        installed,
                        expected,
                    }) => HelperResponse::VersionMismatch {
                        installed,
                        expected,
                    },
                    Err(e) => err("bad_request", e.to_string()),
                };
                if let Ok(mut encoded) = serde_json::to_vec(&resp) {
                    encoded.push(b'\n');
                    if write_half.write_all(&encoded).await.is_err() {
                        break;
                    }
                }
                line.clear();
            }
        });
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let mut args = std::env::args().skip(1);
    let mut socket_path = PathBuf::from("/var/run/meowoo-helper.sock");
    let mut root_dir = PathBuf::from("/Library/Application Support/MeowooHelper");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => {
                if let Some(p) = args.next() {
                    socket_path = PathBuf::from(p);
                }
            }
            "--root" => {
                if let Some(p) = args.next() {
                    root_dir = PathBuf::from(p);
                }
            }
            _ => {}
        }
    }

    let daemon = Arc::new(Mutex::new(HelperDaemon::new(root_dir, None)));
    #[cfg(unix)]
    if let Err(e) = serve_unix(socket_path, daemon).await {
        warn!(error = %e, "meowoo-helper exited with error");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privileged_config_gate_rejects_public_lan_and_custom_listeners() {
        assert!(verify_privileged_config("mixed-port: 7890\nallow-lan: false\n").is_ok());
        assert!(
            verify_privileged_config("allow-lan: true\n").is_err(),
            "allow-lan without lan-allowed-ips must be rejected"
        );
        assert!(
            verify_privileged_config("allow-lan: true\nlan-allowed-ips:\n  - 0.0.0.0/0\n").is_err(),
            "public CIDR must be rejected"
        );
        assert!(
            verify_privileged_config(
                "allow-lan: true\nlan-allowed-ips:\n  - 127.0.0.0/8\n  - 192.168.0.0/16\n"
            )
            .is_ok()
        );
        assert!(
            verify_privileged_config(
                "listeners:\n  - name: evil\n    type: mixed\n    port: 9999\n"
            )
            .is_err()
        );
    }

    #[tokio::test]
    async fn helper_rejects_symlink_archive_and_low_version() {
        let tmp = tempfile::tempdir().unwrap();
        let mut daemon = HelperDaemon::new(tmp.path().join("root"), None);

        let resp = daemon
            .handle(HelperRequest::InstallCoreArchive {
                version: "0.29.0".into(),
                archive_path: "/nonexistent.tar.gz".into(),
                expected_sha256: "00".into(),
                proxy_port: None,
            })
            .await;
        assert!(matches!(resp, HelperResponse::Error { ref code, .. } if code == "version_floor"));

        #[cfg(unix)]
        {
            let target = tmp.path().join("real.tar.gz");
            fs::write(&target, b"hello").unwrap();
            let link = tmp.path().join("sym.tar.gz");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            let resp = daemon
                .handle(HelperRequest::InstallCoreArchive {
                    version: "0.30.0".into(),
                    archive_path: link.to_string_lossy().into(),
                    expected_sha256: compute_sha256_hex(b"hello"),
                    proxy_port: None,
                })
                .await;
            assert!(
                matches!(resp, HelperResponse::Error { ref code, .. } if code == "unsafe_archive")
            );
        }
    }
}
