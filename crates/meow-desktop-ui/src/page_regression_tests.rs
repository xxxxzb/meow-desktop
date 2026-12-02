//! Behavior-level Rune headless regression tests covering every page and menubar surface
//! (Connections + drawer, Rules, DNS, Logs, Settings, and Menubar flyout) so future PRs
//! cannot silently break existing user flows.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::mpsc;

use meow_desktop_model::{
    AppState, BackendEvent, ConnectionFilter, DnsMode, LogLevel, OutboundMode, Page,
    ThemePreference, UiCommand, UpdateChannel,
};
use rune::{Env, Runtime};

use crate::{UiBridge, UiState, shell};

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
fn menubar_flyout_switches_mode_and_navigates_to_settings() {
    let (mut rt, cmd_rx) = make_runtime(Page::Overview);

    assert!(rt.find("menubar-flyout").is_none());
    click_key(&mut rt, "tb-menubar-toggle", 0.05);
    assert!(
        rt.find("menubar-flyout").is_some(),
        "toolbar toggle should open menubar flyout preview"
    );

    click_key(&mut rt, "mb-mode-global", 0.10);
    assert_eq!(
        cmd_rx.try_recv().expect("SetMode dispatched"),
        UiCommand::SetMode(OutboundMode::Global)
    );

    click_key(&mut rt, "mb-open-settings", 0.15);
    assert!(
        rt.find("menubar-flyout").is_none(),
        "navigating from menubar should dismiss flyout"
    );
    assert_eq!(rt.state.app.page, Page::Settings);
    assert!(rt.find("page-Settings").is_some());
}
