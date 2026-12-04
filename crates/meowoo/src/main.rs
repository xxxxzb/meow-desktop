//! Meowoo executable: wires the Tokio backend actor, live `meow` core supervisor,
//! platform services, and the Rune GUI without directly depending on `rune`.

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
compile_error!(
    "Meowoo only supports Apple Silicon macOS (aarch64-apple-darwin); Intel Mac (x86_64) is not supported."
);

mod backend;
mod error_format;
mod helper_bridge;
mod log_file;
mod traffic_accounting;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use meowoo_core_manager::paths::AppDirs;
use meowoo_model::{AppSettings, AppState, BackendEvent, Port, UiCommand};
use meowoo_platform::helper::{HelperEndpointPolicy, resolve_helper_endpoint_from_env};
use meowoo_platform::{SystemProxyPolicy, resolve_system_proxy_policy_from_env};
use meowoo_ui::{LaunchMode, UiBridge, acquire_single_instance, is_headless_invocation, run_app};
use tracing::{info, warn};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

const APP_ID: &str = "app.meowoo";
const DEV_APP_ID: &str = "app.meowoo.dev";

fn init_tracing(logs_dir: Option<&Path>) {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "meowoo=info,meowoo_core_manager=info,meowoo_core_client=info".into());
    if let Some(dir) = logs_dir {
        match log_file::RotatingLogWriter::new(dir) {
            Ok(file_writer) => {
                let _ = tracing_subscriber::registry()
                    .with(env_filter)
                    .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
                    .with(
                        tracing_subscriber::fmt::layer()
                            .with_ansi(false)
                            .with_writer(file_writer),
                    )
                    .try_init();
                return;
            }
            Err(err) => {
                eprintln!(
                    "meowoo: failed to initialize app log file in {}: {err}",
                    dir.display()
                );
            }
        }
    }
    let _ = tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .try_init();
}

fn should_enable_file_logging(headless: bool, live_headless: bool) -> bool {
    !headless || live_headless
}

fn main() {
    // Detached `--apply-app-update` helper mode must run before single-instance locking or GUI init.
    if let Some(exit_code) = meowoo_platform::app_update::run_apply_helper_if_requested() {
        std::process::exit(exit_code);
    }

    let headless = is_headless_invocation();
    let background_flag = has_background_flag(std::env::args_os().skip(1));
    let launch_mode = resolve_launch_mode(headless, background_flag);

    let env_data_dir = std::env::var_os("MEOWOO_DATA_DIR");
    let live_headless = should_run_live_headless(
        headless,
        std::env::var_os("MEOWOO_LIVE_HEADLESS").as_deref(),
        env_data_dir.as_deref(),
    );

    // Headless Rune snapshot/script runs render scenes deterministically without touching live core,
    // OS state, or `~/Library/Application Support/Meowoo/logs`, unless `MEOWOO_LIVE_HEADLESS=1` is
    // paired with an explicit isolated `MEOWOO_DATA_DIR`.
    if !should_enable_file_logging(headless, live_headless) {
        init_tracing(None);
        if std::env::var_os("MEOWOO_LIVE_HEADLESS").is_some() {
            warn!(
                "MEOWOO_LIVE_HEADLESS requires MEOWOO_DATA_DIR; falling back to pure headless mode"
            );
        }
        run_app(AppState::default(), None, LaunchMode::Foreground);
        return;
    }

    if !live_headless {
        let app_id = if std::env::var_os("MEOWOO_DEV").is_some() {
            DEV_APP_ID
        } else {
            APP_ID
        };
        if !acquire_single_instance(app_id) {
            init_tracing(None);
            info!("another Meowoo instance is already running; exiting");
            return;
        }
    }

    let dirs = resolve_app_dirs(env_data_dir.as_deref());
    init_tracing(Some(&dirs.logs_dir));
    let settings = load_settings_with_env(
        &dirs,
        std::env::var_os("MEOWOO_DEV").is_some(),
        std::env::var_os("MEOWOO_MIXED_PORT").as_deref(),
    );
    let mut initial_state = AppState::default();
    initial_state.port_draft = settings.mixed_port.to_string();
    initial_state.settings = settings;
    initial_state.config_path_display = dirs.config_yaml.to_string_lossy().into_owned();

    if !live_headless && std::env::var_os("MEOWOO_DEMO").is_some() {
        let color_theme = initial_state.settings.color_theme;
        initial_state = AppState::demo_fixture(initial_state.settings.theme, false);
        initial_state.settings.color_theme = color_theme;
        run_app(initial_state, None, launch_mode);
        return;
    }

    let isolated_data_dir = env_data_dir.as_deref().is_some_and(|d| !d.is_empty());
    let helper_policy =
        resolve_helper_endpoint_from_env(headless || live_headless, isolated_data_dir);
    let sysproxy_policy = resolve_system_proxy_policy_from_env(headless || live_headless);
    let (bridge, shutdown) = build_live_bridge(
        dirs,
        initial_state.settings.clone(),
        !live_headless,
        helper_policy,
        sysproxy_policy,
    );
    run_app(initial_state, Some(bridge), launch_mode);
    // Always run idempotent shutdown when `run_app` returns (covers non-AppKit exits, `--native --frames`, and `--realtime`).
    shutdown.shutdown();
}

#[derive(Clone)]
struct ShutdownHandle {
    cmd_tx: mpsc::SyncSender<UiCommand>,
    backend_started: Arc<AtomicBool>,
    quitting: Arc<AtomicBool>,
    done_rx: Arc<Mutex<Option<mpsc::Receiver<()>>>>,
}

impl ShutdownHandle {
    fn shutdown(&self) {
        self.quitting.store(true, Ordering::Release);
        let _ = self.cmd_tx.try_send(UiCommand::Quit);
        if !self.backend_started.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut guard) = self.done_rx.lock()
            && let Some(rx) = guard.take()
        {
            let _ = rx.recv_timeout(Duration::from_secs(7));
        }
    }
}

fn build_live_bridge(
    dirs: AppDirs,
    actor_settings: AppSettings,
    allow_auto_app_update: bool,
    helper_policy: HelperEndpointPolicy,
    sysproxy_policy: SystemProxyPolicy,
) -> (UiBridge, ShutdownHandle) {
    let (cmd_tx, cmd_rx) = mpsc::sync_channel::<UiCommand>(128);
    let (ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(256);
    let (done_tx, done_rx) = mpsc::sync_channel::<()>(1);
    let waker_slot: backend::SharedWaker = Arc::new(Mutex::new(None));
    let backend_started = Arc::new(AtomicBool::new(false));
    let quitting = Arc::new(AtomicBool::new(false));

    let shutdown = ShutdownHandle {
        cmd_tx: cmd_tx.clone(),
        backend_started: Arc::clone(&backend_started),
        quitting: Arc::clone(&quitting),
        done_rx: Arc::new(Mutex::new(Some(done_rx))),
    };

    let reg_slot = Arc::clone(&waker_slot);
    let ready_waker = Arc::clone(&waker_slot);
    let ready_started = Arc::clone(&backend_started);
    let ready_quitting = Arc::clone(&quitting);
    let quit_handle = shutdown.clone();

    let bridge = UiBridge {
        command_tx: cmd_tx,
        event_rx: ev_rx,
        on_waker_ready: Some(Box::new(move |wake| {
            if let Ok(mut guard) = reg_slot.lock() {
                *guard = Some(wake);
            }
        })),
        // Start Tokio runtime and `meow` core after the first frame paints so window launch stays instant.
        on_ready: Some(Box::new(move || {
            if let Err(err) = meowoo_platform::app_update::acknowledge_update_ready_from_env() {
                warn!(error = %err, "failed to acknowledge app update readiness");
            }
            if ready_quitting.load(Ordering::Acquire) {
                return;
            }
            ready_started.store(true, Ordering::Release);
            let spawn_res = std::thread::Builder::new()
                .name("meowoo-backend-rt".into())
                .spawn(move || {
                    if let Err(err) = dirs.ensure_layout() {
                        warn!(error = %err, "failed to create app data directory");
                    }
                    match tokio::runtime::Builder::new_multi_thread()
                        .enable_all()
                        .thread_name("meowoo-backend")
                        .build()
                    {
                        Ok(rt) => {
                            rt.block_on(backend::run_backend(
                                dirs,
                                actor_settings,
                                allow_auto_app_update,
                                helper_policy,
                                sysproxy_policy,
                                cmd_rx,
                                ev_tx,
                                ready_waker,
                            ));
                            rt.shutdown_timeout(Duration::from_secs(2));
                        }
                        Err(err) => {
                            warn!(error = %err, "failed to create tokio runtime");
                        }
                    }
                    let _ = done_tx.try_send(());
                });
            if let Err(err) = spawn_res {
                warn!(error = %err, "failed to spawn backend thread");
                ready_started.store(false, Ordering::Release);
            }
        })),
        // Invoked from AppKit `applicationWillTerminate:` (non-unwinding FFI); must never call Tokio directly.
        on_quit: Some(Box::new(move || {
            quit_handle.shutdown();
        })),
    };

    (bridge, shutdown)
}

fn resolve_app_dirs(env_data_dir: Option<&OsStr>) -> AppDirs {
    if let Some(dir) = env_data_dir
        && !dir.is_empty()
    {
        return AppDirs::from_root(PathBuf::from(dir));
    }
    AppDirs::default_platform()
}

fn has_background_flag<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    args.into_iter()
        .any(|arg| arg.as_ref() == OsStr::new("--background"))
}

fn resolve_launch_mode(headless: bool, background_flag: bool) -> LaunchMode {
    if !headless && background_flag {
        LaunchMode::Background
    } else {
        LaunchMode::Foreground
    }
}

fn should_run_live_headless(
    headless: bool,
    live_flag: Option<&OsStr>,
    data_dir: Option<&OsStr>,
) -> bool {
    let enabled = live_flag.is_some_and(|v| v == "1" || v == "true");
    let has_isolated_dir = data_dir.is_some_and(|d| !d.is_empty());
    headless && enabled && has_isolated_dir
}

fn load_settings_with_env(
    dirs: &AppDirs,
    dev_mode: bool,
    env_mixed_port: Option<&OsStr>,
) -> AppSettings {
    let mut settings = if let Ok(raw) = std::fs::read_to_string(&dirs.settings_json)
        && let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw)
    {
        parsed
    } else {
        let mut defaults = AppSettings::default();
        if dev_mode {
            defaults.mixed_port = Port::DEV_MIXED;
        }
        defaults
    };
    if let Some(port) = env_mixed_port
        .and_then(|v| v.to_str())
        .and_then(|s| s.parse::<u16>().ok())
        .and_then(|p| Port::try_new(p).ok())
    {
        settings.mixed_port = port;
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick_free_port() -> Port {
        let sock = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("bind ephemeral port");
        let port = sock.local_addr().expect("local addr").port();
        drop(sock);
        Port::try_new(port).expect("ephemeral port >= 1024")
    }

    #[test]
    fn background_flag_parses_and_headless_overrides_background_launch() {
        assert!(!has_background_flag::<[&str; 0], _>([]));
        assert!(!has_background_flag(["--scene", "overview"]));
        assert!(has_background_flag(["--background"]));
        assert!(has_background_flag(["--theme", "dark", "--background"]));

        assert_eq!(resolve_launch_mode(false, false), LaunchMode::Foreground);
        assert_eq!(resolve_launch_mode(false, true), LaunchMode::Background);
        assert_eq!(resolve_launch_mode(true, true), LaunchMode::Foreground);
    }

    #[test]
    fn live_headless_requires_explicit_isolated_data_dir() {
        assert!(!should_run_live_headless(
            true,
            None,
            Some(OsStr::new("/tmp/a"))
        ));
        assert!(!should_run_live_headless(true, Some(OsStr::new("1")), None));
        assert!(!should_run_live_headless(
            true,
            Some(OsStr::new("1")),
            Some(OsStr::new(""))
        ));
        assert!(!should_run_live_headless(
            false,
            Some(OsStr::new("1")),
            Some(OsStr::new("/tmp/a"))
        ));
        assert!(should_run_live_headless(
            true,
            Some(OsStr::new("1")),
            Some(OsStr::new("/tmp/a"))
        ));

        assert!(should_enable_file_logging(false, false));
        assert!(should_enable_file_logging(true, true));
        assert!(!should_enable_file_logging(true, false));
    }

    #[test]
    fn sysproxy_policy_isolates_live_headless_and_explicit_no_sysproxy_opt_out() {
        use meowoo_platform::resolve_system_proxy_policy;

        assert!(matches!(
            resolve_system_proxy_policy(true, None),
            SystemProxyPolicy::DisabledForIsolation { .. }
        ));
        assert!(matches!(
            resolve_system_proxy_policy(false, Some(OsStr::new("1"))),
            SystemProxyPolicy::DisabledForIsolation { .. }
        ));
        assert_eq!(
            resolve_system_proxy_policy(false, None),
            SystemProxyPolicy::Production
        );
    }

    #[test]
    fn env_overrides_data_dir_and_mixed_port_safely() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dirs = resolve_app_dirs(Some(tmp.path().as_os_str()));
        assert_eq!(dirs.root, tmp.path());

        let settings = load_settings_with_env(&dirs, false, Some(OsStr::new("18999")));
        assert_eq!(settings.mixed_port.get(), 18999);

        // Privileged port (< 1024) is ignored and falls back safely.
        let fallback = load_settings_with_env(&dirs, true, Some(OsStr::new("80")));
        assert_eq!(fallback.mixed_port, Port::DEV_MIXED);
    }

    #[test]
    fn on_quit_from_non_tokio_main_thread_stops_backend_without_panicking() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        if meowoo_core_manager::CoreStore::new(dirs.clone(), None)
            .resolve_binary()
            .is_err()
        {
            return;
        }
        let settings = AppSettings {
            mixed_port: pick_free_port(),
            ..AppSettings::default()
        };

        let (mut bridge, shutdown) = build_live_bridge(
            dirs.clone(),
            settings,
            false,
            HelperEndpointPolicy::DisabledForIsolation {
                reason: "unit test",
            },
            SystemProxyPolicy::DisabledForIsolation {
                reason: "unit test",
            },
        );
        // Simulate Rune launching backend in `on_ready` on the main thread (no Tokio context).
        bridge.on_ready.take().expect("on_ready")();

        // Wait until core starts so quit exercises real core teardown.
        let deadline = std::time::Instant::now() + Duration::from_secs(8);
        let mut running = false;
        while std::time::Instant::now() < deadline {
            if let Ok(BackendEvent::CoreStatus(meowoo_model::CoreStatus::Running { .. })) =
                bridge.event_rx.recv_timeout(Duration::from_millis(100))
            {
                running = true;
                break;
            }
        }
        assert!(running, "backend did not reach Running state via on_ready");

        // Call on_quit AND post-run shutdown on a plain non-Tokio thread to prove idempotence and zero panic.
        let on_quit = bridge.on_quit.take().expect("on_quit");
        on_quit();
        shutdown.shutdown();

        assert!(
            !dirs.pid_file.exists(),
            "meow.pid left behind after on_quit"
        );
        assert!(
            !dirs.control_sock.exists(),
            "controller.sock left behind after on_quit"
        );
    }

    #[test]
    fn on_quit_before_on_ready_returns_immediately() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dirs = AppDirs::from_root(tmp.path().to_path_buf());
        let (mut bridge, shutdown) = build_live_bridge(
            dirs,
            AppSettings::default(),
            false,
            HelperEndpointPolicy::DisabledForIsolation {
                reason: "unit test",
            },
            SystemProxyPolicy::DisabledForIsolation {
                reason: "unit test",
            },
        );

        let start = std::time::Instant::now();
        bridge.on_quit.take().expect("on_quit")();
        shutdown.shutdown();
        assert!(
            start.elapsed() < Duration::from_millis(200),
            "on_quit blocked when backend had not started"
        );
    }

    #[test]
    fn verify_meowoo_live_e2e_checks_actual_pid_and_control_sock_names() {
        let dirs = AppDirs::from_root(PathBuf::from("/tmp/meowoo-check"));
        let pid_name = dirs
            .pid_file
            .file_name()
            .and_then(OsStr::to_str)
            .expect("pid filename");
        let sock_name = dirs
            .control_sock
            .file_name()
            .and_then(OsStr::to_str)
            .expect("control socket filename");

        let script_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crates dir")
            .parent()
            .expect("workspace root")
            .join(".agents/skills/verify-meowoo/scripts/verify-meowoo.sh");
        let script = std::fs::read_to_string(&script_path).expect("read verify-meowoo.sh");

        let expected_pid = format!("${{data_dir}}/{pid_name}");
        let expected_sock = format!("${{data_dir}}/{sock_name}");
        assert!(
            script.contains(&expected_pid),
            "verify-meowoo.sh must check stale pid file '{expected_pid}'"
        );
        assert!(
            script.contains(&expected_sock),
            "verify-meowoo.sh must check stale socket '{expected_sock}'"
        );
        assert!(
            !script.contains("control.sock"),
            "verify-meowoo.sh still references stale name 'control.sock'"
        );
    }
}
