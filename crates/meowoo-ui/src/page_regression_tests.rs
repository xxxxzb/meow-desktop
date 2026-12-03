//! Behavior-level Rune headless regression tests covering every page and menubar surface
//! (Connections + drawer, Rules, DNS, Logs, Settings, and Menubar flyout) so future PRs
//! cannot silently break existing user flows.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::{Arc, Mutex, mpsc};

use meowoo_model::{
    AppState, AppUpdateFailureStage, AppUpdateStatus, BackendEvent, ConnectionEntry,
    ConnectionFilter, ConnectionMetadata, ConnectionsSnapshot, CoreStatus, DnsMode, LogLevel,
    ManualUpdateReason, OutboundMode, PAC_AUTO_CONFIG_ENDPOINT, Page, Port, ProcessMemorySnapshot,
    SystemProxyConflictKind, SystemProxyState, SystemProxyTakeoverPrompt, ThemePreference,
    UiCommand, UpdateChannel,
};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::menubar::{self, PopoverEvent, PopoverState};
use crate::{UiBridge, UiState, on_key, on_popover_key, shell};

fn make_runtime(page: Page) -> (Runtime<UiState>, mpsc::Receiver<UiCommand>) {
    let (cmd_tx, cmd_rx) = mpsc::sync_channel::<UiCommand>(32);
    let (_ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(32);
    let bridge = UiBridge {
        command_tx: cmd_tx,
        event_rx: ev_rx,
        on_waker_ready: None,
        on_ready: None,
        on_quit: None,
    };
    let mut app = AppState::demo_fixture(ThemePreference::Dark, false);
    app.page = page;
    let mut rt = Runtime::new(
        UiState::new(app, Some(bridge)),
        shell::view,
        (1280.0, 820.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);
    (rt, cmd_rx)
}

fn click_key(rt: &mut Runtime<UiState>, key: &str, t: f64) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("expected control key '{key}' to be rendered"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(t);
}

#[test]
fn connections_page_filters_opens_drawer_and_closes_all() {
    let (mut rt, cmd_rx) = make_runtime(Page::Connections);

    assert!(rt.find("page-Connections").is_some());
    assert!(rt.find("conn-drawer").is_none());

    // Filter pills update connection filter cleanly.
    click_key(&mut rt, "cx-proxy", 0.05);
    assert_eq!(rt.state.app.conn_filter, ConnectionFilter::Proxy);
    click_key(&mut rt, "cx-direct", 0.10);
    assert_eq!(rt.state.app.conn_filter, ConnectionFilter::Direct);
    click_key(&mut rt, "cx-all", 0.15);
    assert_eq!(rt.state.app.conn_filter, ConnectionFilter::All);

    // Clicking a connection row opens the detail drawer; Escape dismisses it.
    click_key(&mut rt, "conn-c2", 0.20);
    assert_eq!(rt.state.app.selected_conn_id.as_deref(), Some("c2"));
    assert!(
        rt.find("conn-drawer").is_some(),
        "clicking conn-c2 should render conn-drawer"
    );

    rt.update(|s, _| {
        s.app.selected_conn_id = None;
    });
    rt.frame(0.25);
    assert!(rt.find("conn-drawer").is_none());

    // Close-all button dispatches CloseAllConnections.
    click_key(&mut rt, "cx-close-all", 0.30);
    assert_eq!(
        cmd_rx.try_recv().expect("CloseAllConnections dispatched"),
        UiCommand::CloseAllConnections
    );
}

#[test]
fn rules_page_filters_adds_toggles_and_refreshes_providers() {
    let (mut rt, cmd_rx) = make_runtime(Page::Rules);

    assert!(rt.find("page-Rules").is_some());
    assert!(rt.find("rule-add-form").is_none());

    // Filter by OpenAI target chip then restore all.
    click_key(&mut rt, "rule-chip-OpenAI", 0.05);
    assert_eq!(rt.state.app.rule_policy_filter.as_deref(), Some("OpenAI"));
    click_key(&mut rt, "rule-chip-all", 0.10);
    assert!(rt.state.app.rule_policy_filter.is_none());

    // Open add-rule form, type a valid rule, and submit.
    click_key(&mut rt, "rule-add-open", 0.15);
    assert!(rt.find("rule-add-form").is_some());
    rt.update(|s, _| {
        s.add_rule_edit
            .replace_text("DOMAIN-SUFFIX,rust-lang.org,节点选择");
    });
    rt.frame(0.20);
    click_key(&mut rt, "add-rule-submit", 0.25);
    assert_eq!(
        cmd_rx.try_recv().expect("AppendRule dispatched"),
        UiCommand::AppendRule {
            rule: "DOMAIN-SUFFIX,rust-lang.org,节点选择".into()
        }
    );

    // Toggle first rule switch and refresh all rule providers.
    click_key(&mut rt, "rule-sw-0", 0.30);
    assert!(matches!(
        cmd_rx.try_recv().expect("ToggleRule dispatched"),
        UiCommand::ToggleRule { index: 0, .. }
    ));

    click_key(&mut rt, "rp-refresh-all", 0.35);
    assert_eq!(
        cmd_rx
            .try_recv()
            .expect("RefreshAllRuleProviders dispatched"),
        UiCommand::RefreshAllRuleProviders
    );
}

#[test]
fn dns_page_queries_and_flushes_caches() {
    let (mut rt, cmd_rx) = make_runtime(Page::Dns);

    assert!(rt.find("page-Dns").is_some());
    rt.update(|s, _| {
        s.dns_query_edit.replace_text("example.com");
    });
    rt.frame(0.05);
    click_key(&mut rt, "dns-query-btn", 0.10);
    assert_eq!(
        cmd_rx.try_recv().expect("QueryDns dispatched"),
        UiCommand::QueryDns("example.com".into())
    );

    click_key(&mut rt, "dns-flush-cache", 0.15);
    assert_eq!(
        cmd_rx.try_recv().expect("FlushDnsCache dispatched"),
        UiCommand::FlushDnsCache
    );

    click_key(&mut rt, "dns-flush-fakeip", 0.20);
    assert_eq!(
        cmd_rx.try_recv().expect("FlushFakeIp dispatched"),
        UiCommand::FlushFakeIp
    );
}

#[test]
fn logs_page_filters_by_level_and_pauses_stream() {
    let (mut rt, _cmd_rx) = make_runtime(Page::Logs);

    assert!(rt.find("page-Logs").is_some());
    assert!(rt.find("log-1").is_some());
    assert!(!rt.state.app.log_paused);

    click_key(&mut rt, "lv-err", 0.05);
    assert_eq!(rt.state.app.log_level_filter, Some(LogLevel::Error));

    click_key(&mut rt, "lv-all", 0.10);
    assert_eq!(rt.state.app.log_level_filter, None);

    click_key(&mut rt, "log-pause", 0.15);
    assert!(rt.state.app.log_paused);
}

#[test]
fn settings_page_switches_theme_dns_mode_channel_and_log_level() {
    let (mut rt, cmd_rx) = make_runtime(Page::Settings);

    assert!(rt.find("page-Settings").is_some());

    click_key(&mut rt, "theme-浅色", 0.05);
    assert_eq!(rt.state.app.settings.theme, ThemePreference::Light);
    assert!(matches!(
        cmd_rx.try_recv().expect("SaveSettings dispatched"),
        UiCommand::SaveSettings(ref s) if s.theme == ThemePreference::Light
    ));

    click_key(&mut rt, "dns-mode-redir", 0.10);
    assert_eq!(
        cmd_rx.try_recv().expect("SetDnsMode dispatched"),
        UiCommand::SetDnsMode(DnsMode::RedirHost)
    );

    // Scroll down to reach lower settings sections (update channel & log level).
    rt.wheel(640.0, 400.0, -500.0);
    rt.frame(0.15);

    click_key(&mut rt, "ch-alpha", 0.20);
    assert_eq!(
        cmd_rx.try_recv().expect("SetUpdateChannel dispatched"),
        UiCommand::SetUpdateChannel(UpdateChannel::Alpha)
    );

    click_key(&mut rt, "set-lv-err", 0.25);
    assert_eq!(
        cmd_rx.try_recv().expect("SetLogLevel dispatched"),
        UiCommand::SetLogLevel(LogLevel::Error)
    );
}

#[test]
fn main_toolbar_omits_in_window_menubar_preview_toggle() {
    let (rt, _cmd_rx) = make_runtime(Page::Overview);

    assert!(rt.find("page-Overview").is_some());
    assert!(
        rt.find("tb-menubar-toggle").is_none(),
        "toolbar must not render legacy tb-menubar-toggle"
    );
    assert!(
        rt.find("menubar-flyout").is_none(),
        "main window must not render an in-window menubar flyout"
    );
}

#[test]
fn menubar_popover_dispatches_toggles_mode_node_navigation_and_quit() {
    let events: Arc<Mutex<Vec<PopoverEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let events = Arc::clone(&events);
        Arc::new(move |ev: PopoverEvent| {
            events.lock().expect("lock popover events").push(ev);
        })
    };

    let app = AppState::demo_fixture(ThemePreference::Dark, false);
    let mut rt = Runtime::new(
        PopoverState::new(app, Some(sink)),
        menubar::popover_view,
        (340.0, 800.0),
        Env::new(true, 2.0),
    );
    rt.on_key = Some(on_popover_key);
    rt.frame(0.0);
    let (_, active_quit_y) = rt
        .find("mb-quit")
        .expect("mb-quit present in active popover");

    let click_popover = |rt: &mut Runtime<PopoverState>, key: &str, t: f64| {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("expected popover control '{key}' to be rendered"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(t);
    };

    assert!(rt.find("menubar-flyout").is_some());
    assert!(rt.find("mb-sysproxy-sw").is_some());
    assert!(rt.find("mb-tun-sw").is_some());

    click_popover(&mut rt, "mb-sysproxy", 0.05);
    click_popover(&mut rt, "mb-tun", 0.10);
    click_popover(&mut rt, "mb-mode-global", 0.15);
    assert_eq!(rt.state.app.mode, OutboundMode::Global);

    click_popover(&mut rt, "mb-node-东京 02", 0.20);
    click_popover(&mut rt, "mb-all-nodes", 0.25);
    click_popover(&mut rt, "mb-open-settings", 0.30);
    click_popover(&mut rt, "mb-sub-item", 0.35);
    click_popover(&mut rt, "mb-open-win", 0.40);
    click_popover(&mut rt, "mb-open-main", 0.45);
    click_popover(&mut rt, "mb-quit", 0.50);

    // Verify popover keyboard shortcuts (Escape, Cmd+O, Cmd+,, Cmd+Q).
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.55);
    rt.key(KeyEvent {
        key: Key::Command('o'),
        mods: Mods::default(),
    });
    rt.frame(0.60);
    rt.key(KeyEvent {
        key: Key::Command(','),
        mods: Mods::default(),
    });
    rt.frame(0.65);
    rt.key(KeyEvent {
        key: Key::Command('q'),
        mods: Mods::default(),
    });
    rt.frame(0.70);

    let recorded = events.lock().expect("lock popover events").clone();
    assert_eq!(
        recorded,
        vec![
            PopoverEvent::Command(UiCommand::ToggleSystemProxy),
            PopoverEvent::Command(UiCommand::ToggleTun),
            PopoverEvent::Command(UiCommand::SetMode(OutboundMode::Global)),
            PopoverEvent::Command(UiCommand::SelectProxy {
                group: "节点选择".into(),
                node: "东京 02".into(),
            }),
            PopoverEvent::OpenPage(Page::Proxies),
            PopoverEvent::OpenPage(Page::Settings),
            PopoverEvent::OpenPage(Page::Settings),
            PopoverEvent::OpenPage(Page::Overview),
            PopoverEvent::OpenPage(Page::Overview),
            PopoverEvent::Quit,
            PopoverEvent::Dismiss,
            PopoverEvent::OpenPage(Page::Overview),
            PopoverEvent::OpenPage(Page::Settings),
            PopoverEvent::Quit,
        ]
    );

    // Off state renders compactly without sparkline while keeping toggles accessible.
    rt.update(|s, _| {
        s.app.system_proxy = SystemProxyState::Off;
    });
    rt.frame(0.75);
    let (_, off_quit_y) = rt.find("mb-quit").expect("mb-quit present in off popover");
    assert!(
        active_quit_y > off_quit_y,
        "active popover bottom ({active_quit_y}pt) should be lower than compact off popover ({off_quit_y}pt)"
    );
    assert!(rt.find("menubar-flyout").is_some());
    assert!(rt.find("mb-sysproxy").is_some());
    assert!(rt.find("mb-tun").is_some());
}

#[test]
fn menubar_popover_long_primary_group_keeps_all_nodes_inside_340pt_card() {
    const LONG_GROUP: &str = "🚀 全球高速低延迟专线节点自动负载均衡选择组";

    let events: Arc<Mutex<Vec<PopoverEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let events = Arc::clone(&events);
        Arc::new(move |ev: PopoverEvent| {
            events.lock().expect("lock popover events").push(ev);
        })
    };

    let mut app = AppState::demo_fixture(ThemePreference::Dark, false);
    let mut primary = app
        .proxies
        .proxies
        .remove("节点选择")
        .expect("demo fixture contains 节点选择");
    primary.name = LONG_GROUP.into();
    app.proxies
        .proxies
        .retain(|k, p| k == "GLOBAL" || !p.is_group());
    app.proxies.proxies.insert(LONG_GROUP.into(), primary);
    assert_eq!(app.primary_group_name().as_deref(), Some(LONG_GROUP));

    let mut rt = Runtime::new(
        PopoverState::new(app, Some(sink)),
        menubar::popover_view,
        (340.0, 720.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);

    let ([x, _y, w, _h], _opacity) = rt.presented("mb-all-nodes").expect("mb-all-nodes rendered");
    let right_edge = x + w;
    assert!(
        right_edge <= 326.5,
        "mb-all-nodes overflows 340pt popover inner margin: x={x}, w={w}, right_edge={right_edge}"
    );

    let (cx, cy) = rt.find("mb-all-nodes").expect("mb-all-nodes hit center");
    rt.pointer_down(cx, cy);
    rt.pointer_up(cx, cy);
    rt.frame(0.05);

    assert_eq!(
        *events.lock().expect("lock popover events"),
        vec![PopoverEvent::OpenPage(Page::Proxies)]
    );
}

fn assert_dual_memory_geometry(rt: &Runtime<UiState>, label: &str) {
    let ([cx, cy, cw, ch], _) = rt
        .presented("ov-mem-cell")
        .unwrap_or_else(|| panic!("{label}: missing ov-mem-cell"));
    let ([tx, _ty, tw, _th], _) = rt
        .presented("ov-mem-total")
        .unwrap_or_else(|| panic!("{label}: missing ov-mem-total"));
    let ([px, _py, pw, _ph], _) = rt
        .presented("ov-mem-peak")
        .unwrap_or_else(|| panic!("{label}: missing ov-mem-peak"));
    let ([clx, cly, clw, clh], _) = rt
        .presented("ov-mem-client")
        .unwrap_or_else(|| panic!("{label}: missing ov-mem-client"));
    let ([cox, coy, cow, coh], _) = rt
        .presented("ov-mem-core")
        .unwrap_or_else(|| panic!("{label}: missing ov-mem-core"));

    let cell_right = cx + cw;
    let cell_bottom = cy + ch;
    assert!(
        tx + tw <= px + 0.5,
        "{label}: ov-mem-total ({tx}+{tw}) overlaps ov-mem-peak ({px})"
    );
    assert!(
        px + pw <= cell_right - 18.0,
        "{label}: ov-mem-peak overflows 292pt column right padding (peak_right={}, cell_right={cell_right})",
        px + pw
    );
    assert!(
        (cly - coy).abs() < 4.0,
        "{label}: client/core breakdown wrapped onto different lines (client_y={cly}, core_y={coy})"
    );
    assert!(
        clx + clw < cox,
        "{label}: ov-mem-client ({clx}+{clw}) collides with ov-mem-core ({cox})"
    );
    assert!(
        cox + cow <= cell_right - 18.0,
        "{label}: ov-mem-core overflows 292pt column right padding (core_right={}, cell_right={cell_right})",
        cox + cow
    );
    assert!(
        cly + clh <= cell_bottom + 1.0 && coy + coh <= cell_bottom + 1.0,
        "{label}: breakdown overflows cell bottom (client_bottom={}, core_bottom={}, cell_bottom={cell_bottom})",
        cly + clh,
        coy + coh
    );
}

fn texts_under_key(rt: &Runtime<UiState>, key: &str) -> Vec<String> {
    let exact_suffix = format!("/{key}");
    let nested_segment = format!("/{key}/");
    rt.elements()
        .into_iter()
        .filter(|el| !el.exiting)
        .filter(|el| el.path.ends_with(&exact_suffix) || el.path.contains(&nested_segment))
        .filter_map(|el| el.text)
        .collect()
}

#[test]
fn overview_dual_memory_fits_292pt_column_across_sizes_themes_and_large_values() {
    let cases = [
        (
            "default-dark-1280",
            ThemePreference::Dark,
            (1280.0, 820.0),
            None,
        ),
        (
            "default-light-1280",
            ThemePreference::Light,
            (1280.0, 820.0),
            None,
        ),
        ("min-dark-960", ThemePreference::Dark, (960.0, 640.0), None),
        (
            "min-light-960",
            ThemePreference::Light,
            (960.0, 640.0),
            None,
        ),
        (
            "tiny-bytes-kb-960",
            ThemePreference::Dark,
            (960.0, 640.0),
            Some((512u64, 983_040u64, 983_552u64)),
        ),
        (
            "hundreds-mb-960",
            ThemePreference::Dark,
            (960.0, 640.0),
            Some((450_887_680u64, 256_901_120u64, 780_000_000u64)),
        ),
        (
            "multi-gb-960",
            ThemePreference::Light,
            (960.0, 640.0),
            Some((1_331_439_861u64, 1_127_428_915u64, 2_684_354_560u64)),
        ),
        (
            "over-10gb-960",
            ThemePreference::Dark,
            (960.0, 640.0),
            Some((13_250_000_000u64, 11_005_853_696u64, 25_000_000_000u64)),
        ),
    ];

    for (label, theme, size, custom_mem) in cases {
        let mut app = AppState::demo_fixture(theme, false);
        app.page = Page::Overview;
        if let Some((client, core, peak)) = custom_mem {
            app.client_memory_bytes = Some(client);
            app.core_memory_bytes = Some(core);
            app.memory_peak_bytes = peak;
        }
        let mut rt = Runtime::new(
            UiState::new(app, None),
            shell::view,
            size,
            Env::new(theme == ThemePreference::Dark, 2.0),
        );
        rt.frame(0.0);
        assert_dual_memory_geometry(&rt, label);
    }
}

#[test]
fn overview_dual_memory_updates_on_core_stop_while_keeping_client_and_peak() {
    let (cmd_tx, _cmd_rx) = mpsc::sync_channel::<UiCommand>(16);
    let (ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(16);
    let bridge = UiBridge {
        command_tx: cmd_tx,
        event_rx: ev_rx,
        on_waker_ready: None,
        on_ready: None,
        on_quit: None,
    };

    let mut rt = Runtime::new(
        UiState::new(AppState::default(), Some(bridge)),
        shell::view,
        (960.0, 640.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);
    assert_dual_memory_geometry(&rt, "initial-placeholder");
    assert_eq!(texts_under_key(&rt, "ov-mem-total"), vec!["—"]);
    assert_eq!(texts_under_key(&rt, "ov-mem-peak"), vec!["峰值 —"]);
    assert_eq!(texts_under_key(&rt, "ov-mem-client"), vec!["界面", "—"]);
    assert_eq!(texts_under_key(&rt, "ov-mem-core"), vec!["内核", "—"]);

    ev_tx
        .send(BackendEvent::CoreStatus(CoreStatus::Running {
            version: "0.30.0".into(),
            pid: Some(4242),
            started_at_unix: 1_764_640_000,
            under_helper: false,
        }))
        .expect("send running");
    ev_tx
        .send(BackendEvent::ProcessMemory(ProcessMemorySnapshot {
            client_bytes: Some(94_162_125),
            core_bytes: Some(9_227_469),
        }))
        .expect("send running dual memory");
    rt.update(|s, _| {
        assert!(s.drain_backend_events());
    });
    rt.frame(0.05);
    assert_eq!(rt.state.app.client_memory_bytes, Some(94_162_125));
    assert_eq!(rt.state.app.core_memory_bytes, Some(9_227_469));
    assert_eq!(rt.state.app.memory_peak_bytes, 94_162_125 + 9_227_469);
    assert_dual_memory_geometry(&rt, "live-running");
    assert_eq!(texts_under_key(&rt, "ov-mem-total"), vec!["98.6", "MB"]);
    assert_eq!(texts_under_key(&rt, "ov-mem-peak"), vec!["峰值 98.6 MB"]);
    assert_eq!(
        texts_under_key(&rt, "ov-mem-client"),
        vec!["界面", "89.8 MB"]
    );
    assert_eq!(texts_under_key(&rt, "ov-mem-core"), vec!["内核", "8.8 MB"]);

    ev_tx
        .send(BackendEvent::CoreStatus(CoreStatus::Stopped))
        .expect("send stopped");
    rt.update(|s, _| {
        assert!(s.drain_backend_events());
    });
    rt.frame(0.10);
    assert_eq!(rt.state.app.client_memory_bytes, Some(94_162_125));
    assert_eq!(rt.state.app.core_memory_bytes, None);
    assert!(rt.state.app.memory_peak_bytes >= rt.state.app.total_memory_bytes());
    assert_dual_memory_geometry(&rt, "core-stopped");
    assert_eq!(texts_under_key(&rt, "ov-mem-total"), vec!["89.8", "MB"]);
    assert_eq!(texts_under_key(&rt, "ov-mem-peak"), vec!["峰值 98.6 MB"]);
    assert_eq!(
        texts_under_key(&rt, "ov-mem-client"),
        vec!["界面", "89.8 MB"]
    );
    assert_eq!(texts_under_key(&rt, "ov-mem-core"), vec!["内核", "—"]);
}

#[test]
fn settings_page_displays_other_app_conflict_and_drives_takeover_confirmation() {
    let (cmd_tx, cmd_rx) = mpsc::sync_channel::<UiCommand>(32);
    let (ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(32);
    let bridge = UiBridge {
        command_tx: cmd_tx,
        event_rx: ev_rx,
        on_waker_ready: None,
        on_ready: None,
        on_quit: None,
    };

    let mut app = AppState::demo_fixture(ThemePreference::Dark, false);
    app.page = Page::Settings;
    app.active_port = Some(Port::try_new(17890).expect("valid port"));
    app.port_draft = "17890".into();
    app.system_proxy = SystemProxyState::OtherApp {
        endpoint: "127.0.0.1:7890".into(),
    };

    let mut rt = Runtime::new(
        UiState::new(app, Some(bridge)),
        shell::view,
        (1280.0, 820.0),
        Env::new(true, 2.0),
    );
    rt.on_key = Some(on_key);
    rt.frame(0.0);

    // Invalid port input under a fallback active_port (17890 != saved 7890) must revert to 17890.
    click_key(&mut rt, "set-port-in", 0.01);
    rt.update(|s, _| {
        s.port_edit.replace_text("80");
    });
    rt.frame(0.02);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.03);
    assert_eq!(rt.state.port_edit.text, "17890");
    assert_eq!(
        rt.state.app.settings.mixed_port,
        Port::DEFAULT_MIXED,
        "invalid port submission must not mutate saved settings.mixed_port"
    );
    assert!(cmd_rx.try_recv().is_err());
    // Dismiss validation toast before testing takeover card visibility.
    rt.update(|s, _| {
        s.app.toast = None;
    });
    rt.frame(0.04);

    // OtherApp badge, inline status, and toolbar conflict indicator are visible proactively.
    assert!(rt.find("set-sysproxy-other-badge").is_some());
    assert!(rt.find("set-sysproxy-other-status").is_some());
    assert!(rt.find("tb-sysproxy-conflict-dot").is_some());
    assert!(rt.find("sysproxy-takeover-card").is_none());

    // Clicking the Settings system proxy toggle dispatches ToggleSystemProxy.
    click_key(&mut rt, "set-sysproxy", 0.05);
    assert_eq!(
        cmd_rx.try_recv().expect("ToggleSystemProxy dispatched"),
        UiCommand::ToggleSystemProxy
    );

    // Backend requests confirmation for an active local listener.
    ev_tx
        .send(BackendEvent::SystemProxyTakeoverRequired(
            SystemProxyTakeoverPrompt {
                endpoint: "127.0.0.1:7890".into(),
                our_port: 17890,
                kind: SystemProxyConflictKind::ActiveLocalProxy,
            },
        ))
        .expect("send takeover required");
    rt.update(|s, _| {
        s.drain_backend_events();
    });
    rt.frame(0.10);

    assert!(rt.find("sysproxy-takeover-card").is_some());
    assert!(rt.find("sysproxy-takeover-confirm").is_some());
    assert!(rt.find("sysproxy-takeover-cancel").is_some());

    // Clicking cancel closes the confirmation card without dispatching ForceTakeoverSystemProxy.
    click_key(&mut rt, "sysproxy-takeover-cancel", 0.15);
    assert!(rt.find("sysproxy-takeover-card").is_none());
    assert!(cmd_rx.try_recv().is_err());

    // Escape also dismisses the confirmation card cleanly.
    ev_tx
        .send(BackendEvent::SystemProxyTakeoverRequired(
            SystemProxyTakeoverPrompt {
                endpoint: PAC_AUTO_CONFIG_ENDPOINT.into(),
                our_port: 17890,
                kind: SystemProxyConflictKind::PacAutoConfig,
            },
        ))
        .expect("send pac takeover");
    rt.update(|s, _| {
        s.drain_backend_events();
    });
    rt.frame(0.20);
    assert!(rt.find("sysproxy-takeover-card").is_some());
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.25);
    assert!(rt.find("sysproxy-takeover-card").is_none());

    // Confirming takeover dispatches ForceTakeoverSystemProxy, and Ours clears all conflict markers.
    ev_tx
        .send(BackendEvent::SystemProxyTakeoverRequired(
            SystemProxyTakeoverPrompt {
                endpoint: PAC_AUTO_CONFIG_ENDPOINT.into(),
                our_port: 17890,
                kind: SystemProxyConflictKind::PacAutoConfig,
            },
        ))
        .expect("send pac takeover again");
    rt.update(|s, _| {
        s.drain_backend_events();
    });
    rt.frame(0.30);
    click_key(&mut rt, "sysproxy-takeover-confirm", 0.35);
    assert_eq!(
        cmd_rx
            .try_recv()
            .expect("ForceTakeoverSystemProxy dispatched"),
        UiCommand::ForceTakeoverSystemProxy
    );
    assert!(rt.find("sysproxy-takeover-card").is_none());

    ev_tx
        .send(BackendEvent::SystemProxy(SystemProxyState::Ours {
            port: 17890,
        }))
        .expect("send ours");
    rt.update(|s, _| {
        s.drain_backend_events();
    });
    rt.frame(0.40);
    assert!(rt.find("set-sysproxy-other-badge").is_none());
    assert!(rt.find("set-sysproxy-other-status").is_none());
    assert!(rt.find("tb-sysproxy-conflict-dot").is_none());
}

#[test]
fn menubar_popover_displays_other_app_conflict_and_handles_takeover_confirm_and_cancel() {
    let events: Arc<Mutex<Vec<PopoverEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let events = Arc::clone(&events);
        Arc::new(move |ev: PopoverEvent| {
            events.lock().expect("lock popover events").push(ev);
        })
    };

    let mut app = AppState::demo_fixture(ThemePreference::Dark, false);
    app.active_port = Some(Port::try_new(17890).expect("valid port"));
    app.system_proxy = SystemProxyState::OtherApp {
        endpoint: "127.0.0.1:7890".into(),
    };
    app.sysproxy_takeover = Some(SystemProxyTakeoverPrompt {
        endpoint: "127.0.0.1:7890".into(),
        our_port: 17890,
        kind: SystemProxyConflictKind::ActiveLocalProxy,
    });

    let mut rt = Runtime::new(
        PopoverState::new(app, Some(sink)),
        menubar::popover_view,
        (340.0, 900.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);

    assert!(rt.find("mb-sysproxy-other-notice").is_some());
    assert!(rt.find("mb-sysproxy-takeover").is_some());
    let ([cx, _cy, cw, _ch], _) = rt
        .presented("mb-sysproxy-takeover-confirm")
        .expect("confirm button rendered");
    assert!(
        cx + cw <= 326.5,
        "mb-sysproxy-takeover-confirm overflows 340pt popover: x={cx}, w={cw}"
    );

    // Cancel dismisses inline takeover banner and notifies main window.
    let (kx, ky) = rt
        .find("mb-sysproxy-takeover-cancel")
        .expect("cancel button rendered");
    rt.pointer_down(kx, ky);
    rt.pointer_up(kx, ky);
    rt.frame(0.05);
    assert!(rt.find("mb-sysproxy-takeover").is_none());

    // Re-show takeover banner and confirm takeover.
    rt.update(|s, _| {
        s.app.sysproxy_takeover = Some(SystemProxyTakeoverPrompt {
            endpoint: "127.0.0.1:7890".into(),
            our_port: 17890,
            kind: SystemProxyConflictKind::ActiveLocalProxy,
        });
    });
    rt.frame(0.10);
    let (fx, fy) = rt
        .find("mb-sysproxy-takeover-confirm")
        .expect("confirm button rendered");
    rt.pointer_down(fx, fy);
    rt.pointer_up(fx, fy);
    rt.frame(0.15);
    assert!(rt.find("mb-sysproxy-takeover").is_none());

    assert_eq!(
        *events.lock().expect("lock popover events"),
        vec![
            PopoverEvent::DismissSysproxyTakeover,
            PopoverEvent::Command(UiCommand::ForceTakeoverSystemProxy),
        ]
    );
}

#[test]
fn settings_app_update_renders_all_states_dispatches_commands_and_fits_dark_light_sizes() {
    let release_url = "https://github.com/xxxxzb/meowoo/releases/tag/v0.3.0";

    for (theme, size, label) in [
        (ThemePreference::Dark, (1280.0, 820.0), "dark-1280x820"),
        (ThemePreference::Light, (960.0, 640.0), "light-960x640"),
    ] {
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<UiCommand>(32);
        let (_ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(32);
        let bridge = UiBridge {
            command_tx: cmd_tx,
            event_rx: ev_rx,
            on_waker_ready: None,
            on_ready: None,
            on_quit: None,
        };
        let mut app = AppState::demo_fixture(theme, false);
        app.page = Page::Settings;
        let mut rt = Runtime::new(
            UiState::new(app, Some(bridge)),
            shell::view,
            size,
            Env::new(true, 2.0),
        );
        rt.frame(0.0);

        // Scroll down to bring the Application & Core sections cleanly into view.
        rt.wheel(size.0 * 0.6, size.1 * 0.5, -520.0);
        rt.frame(0.05);

        // 1. Idle state -> app-check-update dispatches CheckAppUpdate, toggle dispatches SetAutoCheckAppUpdate.
        assert!(
            rt.find("app-update-row").is_some(),
            "{label}: app-update-row missing"
        );
        assert!(
            rt.find("sb-app-update-pill").is_none(),
            "{label}: sidebar pill must stay hidden when Idle"
        );
        let ([rx, _ry, rw, _rh], _) = rt
            .presented("app-update-row")
            .expect("app-update-row presented");
        let ([bx, _by, bw, _bh], _) = rt
            .presented("app-check-update")
            .expect("app-check-update presented");
        assert!(
            bx + bw <= rx + rw + 0.5,
            "{label}: app-check-update overflows app-update-row"
        );

        click_key(&mut rt, "app-check-update", 0.10);
        assert_eq!(
            cmd_rx.try_recv().expect("CheckAppUpdate dispatched"),
            UiCommand::CheckAppUpdate
        );

        click_key(&mut rt, "set-auto-app-update", 0.15);
        assert_eq!(
            cmd_rx.try_recv().expect("SetAutoCheckAppUpdate dispatched"),
            UiCommand::SetAutoCheckAppUpdate(false)
        );
        assert!(!rt.state.app.settings.auto_check_app_update);

        // 2. Checking -> app-update-busy
        rt.update(|s, _| s.app.app_update = AppUpdateStatus::Checking { manual: true });
        rt.frame(0.20);
        assert!(rt.find("app-update-busy").is_some());
        assert!(rt.find("sb-app-update-pill").is_none());

        // 3. Downloading -> app-update-busy + app-update-progress
        rt.update(|s, _| {
            s.app.app_update = AppUpdateStatus::Downloading {
                version: "0.3.0".into(),
                received_bytes: 8_000_000,
                total_bytes: 16_000_000,
            };
        });
        rt.frame(0.25);
        assert!(rt.find("app-update-busy").is_some());
        assert!(rt.find("app-update-progress").is_some());

        // 4. Verifying -> app-update-busy
        rt.update(|s, _| {
            s.app.app_update = AppUpdateStatus::Verifying {
                version: "0.3.0".into(),
            };
        });
        rt.frame(0.30);
        assert!(rt.find("app-update-busy").is_some());

        // 5. ReadyToRestart -> app-restart-update + sidebar pill visible
        rt.update(|s, _| {
            s.app.app_update = AppUpdateStatus::ReadyToRestart {
                version: "0.3.0".into(),
                release_url: release_url.into(),
                notes: Some("改进稳定性".into()),
            };
        });
        rt.frame(0.35);
        let ([rx, _ry, rw, _rh], _) = rt
            .presented("app-update-row")
            .expect("app-update-row ready");
        let ([bx, _by, bw, _bh], _) = rt
            .presented("app-restart-update")
            .expect("app-restart-update presented");
        assert!(
            bx + bw <= rx + rw + 0.5,
            "{label}: app-restart-update overflows app-update-row"
        );
        assert!(rt.find("sb-app-update-pill").is_some());
        click_key(&mut rt, "app-restart-update", 0.40);
        assert_eq!(
            cmd_rx
                .try_recv()
                .expect("RestartToApplyAppUpdate dispatched"),
            UiCommand::RestartToApplyAppUpdate
        );

        // 6. ManualDownloadRequired -> app-manual-download + sidebar pill visible
        rt.update(|s, _| {
            s.app.app_update = AppUpdateStatus::ManualDownloadRequired {
                version: "0.3.0".into(),
                release_url: release_url.into(),
                reason: ManualUpdateReason::AppTranslocation,
                notes: None,
            };
        });
        rt.frame(0.45);
        assert!(rt.find("sb-app-update-pill").is_some());
        click_key(&mut rt, "app-manual-download", 0.50);
        assert_eq!(
            cmd_rx.try_recv().expect("OpenAppReleasePage dispatched"),
            UiCommand::OpenAppReleasePage(release_url.into())
        );

        // 7. Failed -> app-retry-update dispatches CheckAppUpdate, sidebar pill hidden
        rt.update(|s, _| {
            s.app.app_update = AppUpdateStatus::Failed {
                stage: AppUpdateFailureStage::Verify,
                reason: "签名校验失败".into(),
                retryable: true,
            };
        });
        rt.frame(0.55);
        assert!(rt.find("sb-app-update-pill").is_none());
        click_key(&mut rt, "app-retry-update", 0.60);
        assert_eq!(
            cmd_rx.try_recv().expect("CheckAppUpdate retry dispatched"),
            UiCommand::CheckAppUpdate
        );
    }
}

#[test]
fn sidebar_app_update_pill_fits_960x640_and_navigates_to_settings() {
    let (cmd_tx, _cmd_rx) = mpsc::sync_channel::<UiCommand>(16);
    let (ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(16);
    let bridge = UiBridge {
        command_tx: cmd_tx,
        event_rx: ev_rx,
        on_waker_ready: None,
        on_ready: None,
        on_quit: None,
    };
    let mut app = AppState::demo_fixture(ThemePreference::Dark, false);
    app.page = Page::Overview;
    app.app_update = AppUpdateStatus::ReadyToRestart {
        version: "0.3.0".into(),
        release_url: "https://github.com/xxxxzb/meowoo/releases/tag/v0.3.0".into(),
        notes: None,
    };
    let mut rt = Runtime::new(
        UiState::new(app, Some(bridge)),
        shell::view,
        (960.0, 640.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);

    let ([px, py, pw, ph], _) = rt
        .presented("sb-app-update-pill")
        .expect("sb-app-update-pill rendered");
    assert!(
        px >= 0.0 && px + pw <= 224.0 && py + ph <= 640.0,
        "sb-app-update-pill out of sidebar bounds at 960x640: [{px}, {py}, {pw}, {ph}]"
    );

    click_key(&mut rt, "sb-app-update-pill", 0.05);
    assert_eq!(rt.state.app.page, Page::Settings);

    // Backend RequestAppQuitForUpdate sets pending_quit_for_update cleanly.
    ev_tx
        .send(BackendEvent::RequestAppQuitForUpdate)
        .expect("send quit for update");
    rt.state.drain_backend_events();
    assert!(rt.state.pending_quit_for_update);
}

#[test]
fn menubar_popover_app_update_row_fits_340pt_and_dispatches_ready_and_manual() {
    let release_url = "https://github.com/xxxxzb/meowoo/releases/tag/v0.3.0";
    let events: Arc<Mutex<Vec<PopoverEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let events = Arc::clone(&events);
        Arc::new(move |ev: PopoverEvent| {
            events.lock().expect("lock popover events").push(ev);
        })
    };

    let mut app = AppState::demo_fixture(ThemePreference::Dark, false);
    app.app_update = AppUpdateStatus::Idle;
    let mut rt = Runtime::new(
        PopoverState::new(app, Some(sink)),
        menubar::popover_view,
        (340.0, 820.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);
    assert!(
        rt.find("mb-app-update").is_none(),
        "mb-app-update must be hidden when Idle"
    );

    // ReadyToRestart -> renders mb-app-update within 340pt card and dispatches RestartToApplyAppUpdate.
    rt.update(|s, _| {
        s.app.app_update = AppUpdateStatus::ReadyToRestart {
            version: "0.3.0".into(),
            release_url: release_url.into(),
            notes: None,
        };
    });
    rt.frame(0.05);
    rt.frame(0.60);
    let ([x, _y, w, _h], _) = rt
        .presented("mb-app-update")
        .expect("mb-app-update presented in ready state");
    assert!(
        x + w <= 326.5,
        "mb-app-update overflows 340pt popover inner margin: x={x}, w={w}"
    );
    let (cx, cy) = rt.find("mb-app-update").expect("mb-app-update hit target");
    rt.pointer_down(cx, cy);
    rt.pointer_up(cx, cy);
    rt.frame(0.65);

    // ManualDownloadRequired -> dispatches OpenAppReleasePage.
    rt.update(|s, _| {
        s.app.app_update = AppUpdateStatus::ManualDownloadRequired {
            version: "0.3.0".into(),
            release_url: release_url.into(),
            reason: ManualUpdateReason::ReadOnlyDirectory,
            notes: None,
        };
    });
    rt.frame(0.70);
    rt.frame(1.25);
    let ([x, _y, w, _h], _) = rt
        .presented("mb-app-update")
        .expect("mb-app-update presented in manual state");
    assert!(
        x + w <= 326.5,
        "mb-app-update overflows 340pt popover in manual state: x={x}, w={w}"
    );
    let (cx, cy) = rt.find("mb-app-update").expect("mb-app-update hit target");
    rt.pointer_down(cx, cy);
    rt.pointer_up(cx, cy);
    rt.frame(1.30);

    assert_eq!(
        *events.lock().expect("lock popover events"),
        vec![
            PopoverEvent::Command(UiCommand::RestartToApplyAppUpdate),
            PopoverEvent::Command(UiCommand::OpenAppReleasePage(release_url.into())),
        ]
    );
}

#[test]
fn connections_page_renders_non_empty_backend_snapshot_with_unresolved_ips() {
    let (cmd_tx, _cmd_rx) = mpsc::sync_channel::<UiCommand>(16);
    let (ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(16);
    let bridge = UiBridge {
        command_tx: cmd_tx,
        event_rx: ev_rx,
        on_waker_ready: None,
        on_ready: None,
        on_quit: None,
    };

    let mut app = AppState::default();
    app.page = Page::Connections;
    let mut rt = Runtime::new(
        UiState::new(app, Some(bridge)),
        shell::view,
        (1280.0, 820.0),
        Env::new(true, 2.0),
    );
    rt.frame(0.0);

    assert_eq!(texts_under_key(&rt, "cx-active-count"), vec!["0"]);
    assert!(
        rt.find("conn-empty-state").is_some(),
        "empty connections table should render conn-empty-state"
    );
    assert!(
        texts_under_key(&rt, "conn-table-card")
            .iter()
            .any(|t| t == "暂无活跃连接"),
        "empty connections table should render empty-state copy"
    );

    // Deliver a snapshot matching real meow-rs domain traffic where destinationIP/sourceIP were null -> "".
    ev_tx
        .send(BackendEvent::Connections(ConnectionsSnapshot {
            upload_total: 1024,
            download_total: 8192,
            memory: 13_975_552,
            connections: vec![ConnectionEntry {
                id: "live-1".into(),
                metadata: ConnectionMetadata {
                    network: "tcp".into(),
                    conn_type: "Https".into(),
                    source_ip: String::new(),
                    destination_ip: String::new(),
                    source_port: 53252,
                    destination_port: 443,
                    host: "chatgpt.com".into(),
                    dns_mode: "normal".into(),
                    process: String::new(),
                    process_path: String::new(),
                    sniff_host: String::new(),
                    inbound_name: String::new(),
                    inbound_port: 0,
                },
                upload: 256,
                download: 4096,
                start: "2026-12-03T06:30:03Z".into(),
                chains: vec!["香港 01".into(), "节点选择".into()],
                rule: "Domain".into(),
                rule_payload: "chatgpt.com".into(),
                down_speed: 0,
                up_speed: 0,
            }],
        }))
        .expect("send connections snapshot");

    rt.update(|s, _| {
        assert!(s.drain_backend_events());
    });
    rt.frame(0.05);

    assert_eq!(texts_under_key(&rt, "cx-active-count"), vec!["1"]);
    assert!(
        rt.find("conn-live-1").is_some(),
        "live connection row must be rendered after BackendEvent::Connections"
    );
    assert!(
        rt.find("conn-empty-state").is_none(),
        "conn-empty-state must disappear once live connections arrive"
    );
    let table_texts = texts_under_key(&rt, "conn-table-card");
    assert!(
        table_texts.iter().any(|t| t == "chatgpt.com"),
        "expected chatgpt.com in rendered table texts: {table_texts:?}"
    );
    assert!(
        !table_texts.iter().any(|t| t == "暂无活跃连接"),
        "empty-state copy must disappear once live connections arrive"
    );

    // Clicking the live row opens the detail drawer cleanly even with empty source/destination IP.
    click_key(&mut rt, "conn-live-1", 0.10);
    assert!(rt.find("conn-drawer").is_some());
    let drawer_texts = texts_under_key(&rt, "conn-drawer");
    assert!(
        drawer_texts.iter().any(|t| t == "Domain,chatgpt.com"),
        "expected rule text in drawer: {drawer_texts:?}"
    );
    assert!(
        drawer_texts.iter().any(|t| t == ":53252"),
        "expected fallback source port formatting when sourceIP is empty: {drawer_texts:?}"
    );
}

#[test]
fn table_cards_separate_outer_shadow_and_1px_border_from_inner_clipped_content() {
    let sizes = [(960.0, 640.0), (1280.0, 820.0)];
    let themes = [ThemePreference::Light, ThemePreference::Dark];
    let pages: &[(Page, &str, &str)] = &[
        (Page::Connections, "conn-table-card", "conn-table-header"),
        (Page::Rules, "rule-table-card", "rule-table-header"),
        (Page::Dns, "dns-table-card", "dns-table-header"),
        (Page::Logs, "log-table-card", "log-1"),
    ];

    for theme in themes {
        for size in sizes {
            for &(page, card_key, first_child_key) in pages {
                let mut app = AppState::demo_fixture(theme, false);
                app.page = page;
                if page == Page::Connections {
                    // Also select the last connection row to verify selected fill stays inset.
                    app.selected_conn_id = app.connections.connections.last().map(|c| c.id.clone());
                }
                let mut rt = Runtime::new(
                    UiState::new(app, None),
                    shell::view,
                    size,
                    Env::new(theme == ThemePreference::Dark, 2.0),
                );
                rt.frame(0.0);

                let ([cx, cy, cw, ch], _) = rt
                    .presented(card_key)
                    .unwrap_or_else(|| panic!("{page:?} {theme:?} {size:?}: missing {card_key}"));
                let ([fx, fy, fw, _fh], _) = rt.presented(first_child_key).unwrap_or_else(|| {
                    panic!("{page:?} {theme:?} {size:?}: missing {first_child_key}")
                });

                // Outer card reserves 1px border on all sides via border_layout; inner content
                // starts strictly inside the 1px frame so filled headers/rows never overwrite it.
                assert!(
                    (fx - (cx + 1.0)).abs() <= 0.5,
                    "{page:?} {theme:?} {size:?}: {first_child_key} left ({fx}) must sit 1pt inside {card_key} ({cx})"
                );
                assert!(
                    (fy - (cy + 1.0)).abs() <= 0.5,
                    "{page:?} {theme:?} {size:?}: {first_child_key} top ({fy}) must sit 1pt inside {card_key} ({cy})"
                );
                assert!(
                    ((fx + fw) - (cx + cw - 1.0)).abs() <= 0.5,
                    "{page:?} {theme:?} {size:?}: {first_child_key} right ({}) must sit 1pt inside {card_key} ({})",
                    fx + fw,
                    cx + cw
                );

                // Verify the two-layer structure: card outer -> dedicated inner clip container -> header/row.
                let elements = rt.elements();
                let card_idx = elements
                    .iter()
                    .position(|e| e.key.as_deref() == Some(card_key))
                    .expect("card element present");
                let child_el = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(first_child_key))
                    .expect("first child element present");
                let inner_idx = child_el.parent.expect("child has inner clip parent");
                assert_ne!(
                    inner_idx, card_idx,
                    "{page:?}: {first_child_key} must live inside inner clip container, not directly under outer {card_key}"
                );
                assert_eq!(
                    elements[inner_idx].parent,
                    Some(card_idx),
                    "{page:?}: inner clip container must be a direct child of outer {card_key}"
                );

                // In Latte light theme, the outer card shell must retain its unclipped outer drop shadow.
                let pose = rt
                    .presented_pose(card_key)
                    .expect("card pose should be present");
                if theme == ThemePreference::Light {
                    assert!(
                        pose.shadows().iter().any(|sh| !sh.inset),
                        "{page:?} {size:?}: Latte {card_key} must keep its outer box_shadow on outer shell"
                    );
                }

                // For Connections, verify the selected last row stays strictly above the bottom 1px border.
                if page == Page::Connections {
                    let last_id = rt
                        .state
                        .app
                        .connections
                        .connections
                        .last()
                        .expect("demo connections non-empty")
                        .id
                        .clone();
                    let last_key = format!("conn-{last_id}");
                    let ([_lx, ly, _lw, lh], _) = rt
                        .presented(&last_key)
                        .unwrap_or_else(|| panic!("missing {last_key}"));
                    assert!(
                        ((ly + lh) - (cy + ch - 1.0)).abs() <= 0.5,
                        "{page:?} {theme:?} {size:?}: last row bottom ({}) must sit 1pt above {card_key} bottom ({})",
                        ly + lh,
                        cy + ch
                    );
                }
            }
        }
    }
}
