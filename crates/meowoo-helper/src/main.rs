//! Privileged helper daemon (`meowoo-helper`) for macOS TUN mode.
//!
//! Security boundary:
//! - Only accepts Unix socket connections whose peer UID matches `--allow-uid` or `root` (UID 0).
//! - Never executes a caller-supplied binary path; only runs root-installed `--core` or verified
//!   `.tar.gz` release archives copied with no-symlink checks, SHA-256 verification, version floor
//!   checks, and `-v` / `-t` validation.
//! - Rejects `allow-lan: true` unless every `lan-allowed-ips` CIDR belongs to `ALLOWED_LAN_SOURCES`,
//!   forbids custom `listeners:`, external controller / UI directives, YAML `secret`, privileged
//!   ports (`< 1024`), and non-loopback `bind-address` when `allow-lan` is disabled.
//! - Never modifies macOS system DNS directly (`meow-rs` owns `DnsGuard` in `meow-listener/src/tun/dns.rs`);
//!   always sends `SIGTERM` and waits for graceful core exit on stop, restart, or daemon shutdown so
//!   `meow` cleanly restores routes and DNS.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use meowoo_core_client::{ControlEndpoint, CoreClient};
use meowoo_core_manager::paths::{AppDirs, atomic_write_private};
use meowoo_core_manager::process::{ManagedCore, health_check, validate_config, validate_version};
use meowoo_core_manager::{CoreStore, compute_sha256_hex};
use meowoo_helper_proto::{
    ALLOWED_LAN_SOURCES, HelperRequest, HelperResponse, HelperStatus, PROTOCOL_VERSION,
    decode_request, encode_response,
};
use meowoo_model::{CompatibilityStatus, CoreVersion};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::sync::Mutex;
use tracing::{debug, info, warn};

const DEFAULT_SOCKET_PATH: &str = "/var/run/meowoo-helper.sock";
const DEFAULT_ROOT_DIR: &str = "/Library/Application Support/MeowooHelper";
const MAX_REQUEST_LINE_BYTES: usize = 8 * 1024 * 1024;
const CONTROL_SOCKET_WAIT_TIMEOUT: Duration = Duration::from_secs(5);
const HEALTH_CHECK_TIMEOUT: Duration = Duration::from_secs(6);

const FORBIDDEN_CONFIG_KEYS: &[&str] = &[
    "external-controller",
    "external-controller-tls",
    "external-controller-unix",
    "external-controller-pipe",
    "external-ui",
    "external-ui-url",
    "external-ui-name",
    "secret",
];

const PORT_KEYS: &[&str] = &[
    "mixed-port",
    "port",
    "socks-port",
    "redir-port",
    "tproxy-port",
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct CliOptions {
    socket_path: PathBuf,
    root_dir: PathBuf,
    bundled_core: Option<PathBuf>,
    allow_uid: Option<u32>,
    show_version: bool,
}

impl CliOptions {
    fn parse<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut iter = args.into_iter();
        let mut opts = Self {
            socket_path: PathBuf::from(DEFAULT_SOCKET_PATH),
            root_dir: PathBuf::from(DEFAULT_ROOT_DIR),
            bundled_core: None,
            allow_uid: None,
            show_version: false,
        };
        while let Some(raw) = iter.next() {
            let arg = raw.as_ref().to_string_lossy();
            match arg.as_ref() {
                "--socket" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "--socket requires a path argument".to_string())?;
                    opts.socket_path = PathBuf::from(val.as_ref());
                }
                "--root" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "--root requires a directory argument".to_string())?;
                    opts.root_dir = PathBuf::from(val.as_ref());
                }
                "--core" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "--core requires a binary path argument".to_string())?;
                    opts.bundled_core = Some(PathBuf::from(val.as_ref()));
                }
                "--allow-uid" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "--allow-uid requires a numeric UID".to_string())?;
                    let s = val.as_ref().to_string_lossy();
                    let uid = s
                        .trim()
                        .parse::<u32>()
                        .map_err(|_| format!("invalid --allow-uid '{s}'"))?;
                    opts.allow_uid = Some(uid);
                }
                "-V" | "--version" => {
                    opts.show_version = true;
                }
                other => {
                    return Err(format!("unknown argument: {other}"));
                }
            }
        }
        Ok(opts)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RunningCoreMeta {
    binary: PathBuf,
    mixed_port: Option<u16>,
    control_socket_path: PathBuf,
    secret_file_path: PathBuf,
}

pub struct HelperDaemon {
    dirs: AppDirs,
    store: CoreStore,
    bundled_core: Option<PathBuf>,
    allow_uid: Option<u32>,
    core: Option<ManagedCore>,
    running_meta: Option<RunningCoreMeta>,
    tun_enabled: bool,
    core_version: Option<String>,
    restart_count: u64,
    gave_up: bool,
}

impl HelperDaemon {
    #[must_use]
    pub fn new(root: PathBuf, bundled_core: Option<PathBuf>, allow_uid: Option<u32>) -> Self {
        let dirs = AppDirs::from_root(root);
        let store = CoreStore::new(dirs.clone(), bundled_core.clone());
        Self {
            dirs,
            store,
            bundled_core,
            allow_uid,
            core: None,
            running_meta: None,
            tun_enabled: false,
            core_version: None,
            restart_count: 0,
            gave_up: false,
        }
    }

    fn refresh_running_state(&mut self) -> bool {
        let exited = match &mut self.core {
            Some(c) => !matches!(c.try_wait(), Ok(None)),
            None => false,
        };
        if exited {
            self.core = None;
            self.running_meta = None;
            self.tun_enabled = false;
        }
        self.core.is_some()
    }

    #[must_use]
    pub fn status(&mut self) -> HelperStatus {
        let running = self.refresh_running_state();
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

    pub async fn stop_core(&mut self) {
        if let Some(mut c) = self.core.take() {
            c.stop_gracefully().await;
        }
        self.running_meta = None;
        self.tun_enabled = false;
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
                self.stop_core().await;
                HelperResponse::Ok {
                    status: self.status(),
                }
            }
        }
    }

    /// Resolves ONLY trusted helper-managed core binaries (committed `current.json` inside the
    /// helper root, or the explicit `--core` binary installed by root). Never reads untrusted
    /// environment variables, `PATH`, or user-writable Homebrew directories.
    fn resolve_trusted_core(&self) -> Result<PathBuf, String> {
        if let Some(ptr) = self.store.read_pointer().map_err(|e| e.to_string())? {
            let p = self.store.binary_path_for_version(&ptr.version);
            if let Ok(meta) = fs::symlink_metadata(&p)
                && !meta.file_type().is_symlink()
                && meta.file_type().is_file()
            {
                return Ok(p);
            }
        }
        if let Some(bundled) = &self.bundled_core
            && bundled.is_file()
        {
            return Ok(bundled.clone());
        }
        Err("no trusted meow core binary installed in helper store".into())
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
        let parsed = match verify_privileged_config_value(config_yaml) {
            Ok(v) => v,
            Err(msg) => return err("config_policy_rejected", msg),
        };
        let yaml_tun_enabled = parsed
            .get("tun")
            .and_then(Value::as_object)
            .and_then(|t| t.get("enable"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if yaml_tun_enabled != tun_enabled {
            return err(
                "config_policy_rejected",
                format!(
                    "tun_enabled flag ({tun_enabled}) does not match YAML tun.enable ({yaml_tun_enabled})"
                ),
            );
        }

        if let Err(msg) = validate_abs_no_parent_dir(control_socket_path, "control_socket_path")
            .and_then(|()| validate_abs_no_parent_dir(secret_file_path, "secret_file_path"))
            .and_then(|()| validate_abs_no_parent_dir(home_dir, "home_dir"))
        {
            return err("invalid_path", msg);
        }
        if let Ok(meta) = fs::symlink_metadata(control_socket_path)
            && (meta.file_type().is_symlink() || meta.is_dir())
        {
            return err(
                "invalid_path",
                format!(
                    "refused symlink or directory control_socket_path {}",
                    control_socket_path.display()
                ),
            );
        }

        let secret = match read_plain_file(secret_file_path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).trim().to_string(),
            Err(msg) => return err("invalid_secret_file", msg),
        };
        if secret.is_empty() {
            return err(
                "invalid_secret_file",
                "secret file must not be empty".into(),
            );
        }

        if let Err(e) = self.dirs.ensure_layout() {
            return err("layout_failed", e.to_string());
        }
        let binary = match self.resolve_trusted_core() {
            Ok(b) => b,
            Err(msg) => return err("core_missing", msg),
        };

        // Always validate and run `meow` against the helper's own root-owned `home_dir` so root
        // never writes cache files into a user-writable directory or leaves root-owned files behind
        // after uninstall.
        let candidate_path = self.dirs.root.join("config.candidate.yaml");
        if let Err(e) = atomic_write_private(&candidate_path, config_yaml.as_bytes()) {
            return err("write_config_failed", e.to_string());
        }
        let check_res = validate_config(&binary, &self.dirs.home_dir, &candidate_path).await;
        let _ = fs::remove_file(&candidate_path);
        if let Err(e) = check_res {
            return err("config_invalid", e.to_string());
        }

        let mixed_port = parsed
            .get("mixed-port")
            .and_then(Value::as_u64)
            .and_then(|p| u16::try_from(p).ok())
            .filter(|&p| p > 0);
        let desired_meta = RunningCoreMeta {
            binary: binary.clone(),
            mixed_port,
            control_socket_path: control_socket_path.to_path_buf(),
            secret_file_path: secret_file_path.to_path_buf(),
        };

        // Seamless hot-reload path: when the supervised core is already running on the same
        // binary, mixed-port, and control paths, apply via `PUT /configs?force=true` so TUN
        // toggles and settings changes never drop active ports or WebSocket streams.
        if self.refresh_running_state() && self.running_meta.as_ref() == Some(&desired_meta) {
            let client = CoreClient::new(
                ControlEndpoint::Unix(control_socket_path.to_path_buf()),
                Some(secret),
            );
            if let Err(e) = client.reload_config_yaml(config_yaml).await {
                let msg = e.to_string();
                let code = classify_tun_apply_error(tun_enabled, &msg);
                warn!(code, error = %msg, "helper hot-reload failed; keeping existing core intact");
                return err(code, msg);
            }
            match client.configs().await {
                Ok(cfg) if cfg.tun_enable == tun_enabled => {}
                Ok(cfg) => {
                    let msg = if tun_enabled {
                        "内核热重载后 TUN 未处于运行状态（可能权限不足或被其他 VPN 占用）"
                            .to_string()
                    } else {
                        format!(
                            "内核热重载后 TUN 状态仍为 {}，未能按预期关闭",
                            cfg.tun_enable
                        )
                    };
                    return err("tun_apply_failed", msg);
                }
                Err(e) => {
                    return err(
                        "tun_apply_failed",
                        format!("热重载后无法确认 TUN 状态: {e}"),
                    );
                }
            }
            if let Err(e) = atomic_write_private(&self.dirs.config_yaml, config_yaml.as_bytes()) {
                return err("write_config_failed", e.to_string());
            }
            self.tun_enabled = tun_enabled;
            return HelperResponse::Ok {
                status: self.status(),
            };
        }

        // Spawn / restart path: stop any prior core gracefully (SIGTERM -> wait so `meow` cleans
        // up TUN routes & restores macOS DNS), then spawn and verify readiness.
        if self.core.is_some() {
            self.stop_core().await;
            self.restart_count = self.restart_count.saturating_add(1);
        }

        if let Err(e) = atomic_write_private(&self.dirs.config_yaml, config_yaml.as_bytes()) {
            return err("write_config_failed", e.to_string());
        }

        let mut run_dirs = self.dirs.clone();
        run_dirs.control_sock = control_socket_path.to_path_buf();
        run_dirs.secret_file = secret_file_path.to_path_buf();

        let mut child =
            match ManagedCore::spawn_with_args(&binary, &run_dirs, &["--no-external-plugins"]) {
                Ok(c) => c,
                Err(e) => return err("spawn_failed", e.to_string()),
            };

        if let Err(msg) =
            wait_for_control_socket(&mut child, control_socket_path, CONTROL_SOCKET_WAIT_TIMEOUT)
                .await
        {
            child.stop_gracefully().await;
            return err("spawn_failed", msg);
        }
        grant_socket_access(control_socket_path, self.allow_uid);

        let client = CoreClient::new(
            ControlEndpoint::Unix(control_socket_path.to_path_buf()),
            Some(secret),
        );
        let ready_ver = match mixed_port {
            Some(port) => health_check(&client, port, HEALTH_CHECK_TIMEOUT)
                .await
                .map_err(|e| e.to_string()),
            None => wait_for_api_version(&client, HEALTH_CHECK_TIMEOUT).await,
        };

        let live_version = match ready_ver {
            Ok(v) => v,
            Err(msg) => {
                child.stop_gracefully().await;
                return err("health_check_failed", msg);
            }
        };

        let effective_tun = if tun_enabled {
            match client.configs().await {
                Ok(cfg) => cfg.tun_enable,
                Err(_) => false,
            }
        } else {
            false
        };

        self.core = Some(child);
        self.running_meta = Some(desired_meta);
        self.core_version = Some(live_version);
        self.tun_enabled = effective_tun;

        if tun_enabled && !effective_tun {
            return err(
                "tun_apply_failed",
                "内核已启动但 TUN 接口未能建立（可能权限不足或被其他 VPN 服务占用）".into(),
            );
        }

        HelperResponse::Ok {
            status: self.status(),
        }
    }
}

fn classify_tun_apply_error(tun_enabled: bool, msg: &str) -> &'static str {
    if !tun_enabled {
        return "reload_failed";
    }
    let lower = msg.to_ascii_lowercase();
    if lower.contains("busy")
        || lower.contains("in use")
        || lower.contains("already exists")
        || lower.contains("conflict")
        || lower.contains("other")
        || lower.contains("named `type: tun`")
    {
        "tun_blocked"
    } else {
        "tun_apply_failed"
    }
}

async fn wait_for_control_socket(
    child: &mut ManagedCore,
    socket_path: &Path,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if socket_path.exists() {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("meow exited prematurely ({status})"));
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    Err(format!(
        "timed out waiting for control socket {}",
        socket_path.display()
    ))
}

async fn wait_for_api_version(client: &CoreClient, timeout: Duration) -> Result<String, String> {
    let deadline = Instant::now() + timeout;
    let mut last_err = "timed out waiting for core /version".to_string();
    while Instant::now() < deadline {
        match client.version().await {
            Ok(info) => return Ok(info.version),
            Err(e) => last_err = e.to_string(),
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    Err(last_err)
}

#[cfg(unix)]
fn grant_socket_access(socket_path: &Path, allow_uid: Option<u32>) {
    use std::os::unix::fs::PermissionsExt as _;
    if let Err(e) = fs::set_permissions(socket_path, fs::Permissions::from_mode(0o600)) {
        debug!(
            socket = %socket_path.display(),
            error = %e,
            "failed to chmod socket to 0600"
        );
    }
    if let Some(uid) = allow_uid {
        match std::os::unix::fs::chown(socket_path, Some(uid), None) {
            Ok(()) => {
                debug!(
                    socket = %socket_path.display(),
                    uid,
                    "granted 0600 socket ownership to allowed UID"
                );
            }
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                debug!(
                    socket = %socket_path.display(),
                    uid,
                    "skipping socket chown while running unprivileged"
                );
            }
            Err(e) => {
                warn!(
                    socket = %socket_path.display(),
                    uid,
                    error = %e,
                    "failed to chown socket to allowed UID"
                );
            }
        }
    }
}

#[cfg(not(unix))]
fn grant_socket_access(_socket_path: &Path, _allow_uid: Option<u32>) {}

fn validate_abs_no_parent_dir(path: &Path, field: &str) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("{field} must be an absolute path"));
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(format!("{field} must not contain '..'"));
    }
    Ok(())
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
    verify_privileged_config_value(config_yaml).map(|_| ())
}

fn verify_privileged_config_value(config_yaml: &str) -> Result<Value, String> {
    let parsed: Value =
        serde_saphyr::from_str(config_yaml).map_err(|e| format!("YAML parse error: {e}"))?;
    let Some(map) = parsed.as_object() else {
        return Err("config must be a mapping".into());
    };
    if let Some(listeners) = map.get("listeners")
        && !listeners.is_null()
    {
        let Some(arr) = listeners.as_array() else {
            return Err("listeners must be an array".into());
        };
        if !arr.is_empty() {
            return Err("custom listeners are forbidden under privileged helper".into());
        }
    }

    for &key in FORBIDDEN_CONFIG_KEYS {
        if let Some(val) = map.get(key)
            && !is_empty_yaml_value(val)
        {
            return Err(format!(
                "directive '{key}' is forbidden under privileged helper"
            ));
        }
    }

    for &port_key in PORT_KEYS {
        if let Some(val) = map.get(port_key)
            && !val.is_null()
        {
            let Some(port) = val.as_u64() else {
                return Err(format!("'{port_key}' must be an unsigned integer"));
            };
            if port > 0 && port < 1024 {
                return Err(format!(
                    "privileged port {port} in '{port_key}' is forbidden under helper"
                ));
            }
            if port > u64::from(u16::MAX) {
                return Err(format!("port {port} in '{port_key}' out of range"));
            }
        }
    }

    if let Some(tun) = map.get("tun")
        && !tun.is_null()
        && !tun.is_object()
    {
        return Err("tun section must be a mapping".into());
    }

    let allow_lan = map
        .get("allow-lan")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if allow_lan {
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
    } else if let Some(bind) = map.get("bind-address").and_then(Value::as_str) {
        let trimmed = bind.trim();
        if !trimmed.is_empty() && !is_loopback_bind(trimmed) {
            return Err(format!(
                "non-loopback bind-address '{trimmed}' is forbidden when allow-lan is false"
            ));
        }
    }

    Ok(parsed)
}

fn is_empty_yaml_value(val: &Value) -> bool {
    match val {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

fn is_loopback_bind(addr: &str) -> bool {
    matches!(addr, "127.0.0.1" | "::1" | "localhost")
}

#[must_use]
pub fn is_peer_uid_authorized(peer_uid: u32, allow_uid: Option<u32>, own_uid: Option<u32>) -> bool {
    if peer_uid == 0 {
        return true;
    }
    match allow_uid {
        Some(allowed) => peer_uid == allowed,
        None => own_uid.is_some_and(|u| peer_uid == u),
    }
}

fn err(code: &str, message: String) -> HelperResponse {
    HelperResponse::Error {
        code: code.to_string(),
        message,
    }
}

#[cfg(unix)]
fn own_uid_from_socket(socket_path: &Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt as _;
    fs::symlink_metadata(socket_path).ok().map(|m| m.uid())
}

#[cfg(unix)]
async fn read_bounded_line<R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut R,
    out: &mut Vec<u8>,
    max_bytes: usize,
) -> io::Result<usize> {
    out.clear();
    let mut total = 0;
    loop {
        let buf = reader.fill_buf().await?;
        if buf.is_empty() {
            return Ok(total);
        }
        let (take, done) = match buf.iter().position(|&b| b == b'\n') {
            Some(idx) => (idx + 1, true),
            None => (buf.len(), false),
        };
        if total + take > max_bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request line exceeded maximum frame size",
            ));
        }
        out.extend_from_slice(&buf[..take]);
        reader.consume(take);
        total += take;
        if done {
            return Ok(total);
        }
    }
}

#[cfg(unix)]
async fn serve_unix(
    socket_path: PathBuf,
    allow_uid: Option<u32>,
    daemon: Arc<Mutex<HelperDaemon>>,
) -> io::Result<()> {
    if let Some(parent) = socket_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Ok(meta) = fs::symlink_metadata(&socket_path)
        && !meta.is_dir()
    {
        let _ = fs::remove_file(&socket_path);
    }

    let listener = tokio::net::UnixListener::bind(&socket_path)?;
    let own_uid = own_uid_from_socket(&socket_path);
    grant_socket_access(&socket_path, allow_uid);

    info!(
        socket = %socket_path.display(),
        allow_uid = ?allow_uid,
        protocol_version = PROTOCOL_VERSION,
        "meowoo-helper listening"
    );

    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;

    loop {
        tokio::select! {
            _ = sigterm.recv() => {
                info!("meowoo-helper received SIGTERM; shutting down core gracefully");
                break;
            }
            _ = tokio::signal::ctrl_c() => {
                info!("meowoo-helper received SIGINT; shutting down core gracefully");
                break;
            }
            accepted = listener.accept() => {
                let (mut stream, _) = accepted?;
                let peer_uid = stream.peer_cred().ok().map(|c| c.uid());
                let authorized = peer_uid
                    .is_some_and(|uid| is_peer_uid_authorized(uid, allow_uid, own_uid));
                if !authorized {
                    warn!(
                        peer_uid = ?peer_uid,
                        allow_uid = ?allow_uid,
                        "rejected unauthorized unix socket peer"
                    );
                    let resp = err(
                        "unauthorized",
                        format!("peer UID {peer_uid:?} is not authorized"),
                    );
                    if let Ok(encoded) = encode_response(&resp) {
                        let _ = stream.write_all(&encoded).await;
                        let _ = stream.flush().await;
                    }
                    continue;
                }

                let daemon = Arc::clone(&daemon);
                tokio::spawn(async move {
                    let (read_half, mut write_half) = stream.into_split();
                    let mut reader = BufReader::new(read_half);
                    let mut line = Vec::new();
                    while let Ok(n) = read_bounded_line(&mut reader, &mut line, MAX_REQUEST_LINE_BYTES).await {
                        if n == 0 {
                            break;
                        }
                        let resp = match decode_request(&line) {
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
                        if let Ok(encoded) = encode_response(&resp)
                            && write_half.write_all(&encoded).await.is_err()
                        {
                            break;
                        }
                    }
                });
            }
        }
    }

    daemon.lock().await.stop_core().await;
    let _ = fs::remove_file(&socket_path);
    info!("meowoo-helper shut down cleanly");
    Ok(())
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let opts = match CliOptions::parse(std::env::args_os().skip(1)) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("meowoo-helper: {msg}");
            std::process::exit(2);
        }
    };

    if opts.show_version {
        println!(
            "meowoo-helper {} (protocol v{})",
            env!("CARGO_PKG_VERSION"),
            PROTOCOL_VERSION
        );
        return;
    }

    let daemon = Arc::new(Mutex::new(HelperDaemon::new(
        opts.root_dir,
        opts.bundled_core,
        opts.allow_uid,
    )));
    #[cfg(unix)]
    if let Err(e) = serve_unix(opts.socket_path, opts.allow_uid, daemon).await {
        warn!(error = %e, "meowoo-helper exited with error");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn cli_parses_allow_uid_socket_root_and_core() {
        let opts = CliOptions::parse([
            "--socket",
            "/tmp/h.sock",
            "--root",
            "/tmp/h-root",
            "--core",
            "/tmp/meow",
            "--allow-uid",
            "501",
        ])
        .unwrap();
        assert_eq!(opts.socket_path, PathBuf::from("/tmp/h.sock"));
        assert_eq!(opts.root_dir, PathBuf::from("/tmp/h-root"));
        assert_eq!(opts.bundled_core, Some(PathBuf::from("/tmp/meow")));
        assert_eq!(opts.allow_uid, Some(501));

        assert!(CliOptions::parse(["--allow-uid", "not-a-uid"]).is_err());
        assert!(CliOptions::parse(["--unknown"]).is_err());
    }

    #[test]
    fn peer_uid_policy_allows_only_configured_uid_and_root() {
        assert!(is_peer_uid_authorized(0, Some(501), Some(0)));
        assert!(is_peer_uid_authorized(501, Some(501), Some(0)));
        assert!(!is_peer_uid_authorized(502, Some(501), Some(0)));
        assert!(!is_peer_uid_authorized(501, Some(502), Some(501)));
        // Without explicit --allow-uid: root + own UID only
        assert!(is_peer_uid_authorized(0, None, Some(501)));
        assert!(is_peer_uid_authorized(501, None, Some(501)));
        assert!(!is_peer_uid_authorized(502, None, Some(501)));
    }

    #[test]
    fn privileged_config_gate_rejects_public_lan_custom_listeners_controllers_and_priv_ports() {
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
        assert!(
            verify_privileged_config("external-controller: 0.0.0.0:9090\n").is_err(),
            "external-controller in YAML must be rejected"
        );
        assert!(
            verify_privileged_config("external-ui: /etc\n").is_err(),
            "external-ui in YAML must be rejected"
        );
        assert!(
            verify_privileged_config("secret: leaked\n").is_err(),
            "YAML secret must be rejected"
        );
        assert!(
            verify_privileged_config("mixed-port: 80\n").is_err(),
            "privileged port < 1024 must be rejected"
        );
        assert!(
            verify_privileged_config("allow-lan: false\nbind-address: 0.0.0.0\n").is_err(),
            "non-loopback bind-address with allow-lan: false must be rejected"
        );
        assert!(verify_privileged_config("allow-lan: false\nbind-address: 127.0.0.1\n").is_ok());
    }

    #[tokio::test]
    async fn helper_rejects_symlink_archive_and_low_version() {
        let tmp = tempfile::tempdir().unwrap();
        let mut daemon = HelperDaemon::new(tmp.path().join("root"), None, None);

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
