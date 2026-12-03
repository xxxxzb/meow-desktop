//! UI state wrapper (holds pure `AppState`, Rune `TextEdit` controllers, backend bridge,
//! and multi-window handles for coordinating the native menu bar popover and Dock icon).

use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use meowoo_model::{
    AppState, AppUpdateStatus, BackendEvent, ColorTheme, OutboundMode, Page, SystemProxyState,
    ThemePreference, ToastLevel, ToastNotice, UiCommand,
};
use rune::{Align, AppHandle, DisplayTarget, OverlayPlacement, ScreenEdge, TextEdit};

use crate::menubar::PopoverState;
use crate::native_tray;
use crate::tray_logic::{
    DisplayBounds, PopoverAction, PopoverToggleGate, RawTrayRect, compute_popover_anchor,
};

const TOAST_AUTO_DISMISS: Duration = Duration::from_millis(4500);

pub type WakeFn = Box<dyn Fn() + Send + Sync>;
pub type WakerRegistrar = Box<dyn FnOnce(WakeFn) + Send>;
pub type ReadyCallback = Box<dyn FnOnce() + Send>;
pub type QuitCallback = Box<dyn Fn() + Send + Sync>;

/// Non-Rune channel bundle connecting the Tokio backend actor to the Rune UI loop.
pub struct UiBridge {
    pub command_tx: SyncSender<UiCommand>,
    pub event_rx: Receiver<BackendEvent>,
    pub on_waker_ready: Option<WakerRegistrar>,
    pub on_ready: Option<ReadyCallback>,
    pub on_quit: Option<QuitCallback>,
}

/// Live multi-window coordination handles attached to `"main"` outside headless unit tests.
pub(crate) struct DesktopShell {
    pub main_handle: AppHandle<UiState>,
    pub popover_handle: AppHandle<PopoverState>,
    pub toggle_gate: Arc<Mutex<PopoverToggleGate>>,
    pub displays: Vec<DisplayBounds>,
}

/// Top-level Rune window state.
pub struct UiState {
    pub app: AppState,
    pub bridge: Option<UiBridge>,
    pub(crate) desktop: Option<DesktopShell>,
    /// Renders the standalone macOS menubar flyout scene when enabled (e.g. `--scene menubar`).
    pub menubar_only: bool,
    /// Whether the lightweight toolbar color-theme preset popover is currently open.
    pub theme_popover_open: bool,
    /// Timestamp when the current toast appeared, used to auto-dismiss `Info`/`Success` notices.
    pub toast_shown_at: Option<Instant>,
    /// Tracks an in-flight `ToggleSystemProxy` triggered from the native macOS tray context menu
    /// so a conflict prompt still activates a minimized or occluded main window.
    pending_tray_sysproxy_toggle: bool,
    /// Set when the backend has spawned the detached updater helper and requests clean app exit.
    pub(crate) pending_quit_for_update: bool,

    // Rune text-edit controllers synchronized with `app` filter/input fields.
    pub proxy_search_edit: TextEdit,
    pub conn_search_edit: TextEdit,
    pub rule_search_edit: TextEdit,
    pub add_rule_edit: TextEdit,
    pub dns_query_edit: TextEdit,
    pub dns_search_edit: TextEdit,
    pub log_search_edit: TextEdit,
    pub port_edit: TextEdit,
    /// Inline validation error for the Settings mixed-port input (`set-port-in`).
    pub port_error: Option<String>,
    pub sub_name_edit: TextEdit,
    pub sub_source_edit: TextEdit,
    /// Inline validation error for the Settings add-subscription form (`sub-add-form`).
    pub sub_form_error: Option<String>,
    pub empty_sub_url_edit: TextEdit,
}

/// Applies optimistic local UI updates shared between the main window and menubar popover.
pub(crate) fn apply_optimistic_command(app: &mut AppState, cmd: &UiCommand) {
    match cmd {
        UiCommand::SetMode(m) => app.mode = *m,
        UiCommand::ToggleSystemProxy => {
            app.sysproxy_takeover = None;
            app.system_proxy = if app.system_proxy.is_ours() {
                SystemProxyState::Off
            } else {
                SystemProxyState::Ours {
                    port: app.active_mixed_port().get(),
                }
            };
        }
        UiCommand::ForceTakeoverSystemProxy => {
            app.sysproxy_takeover = None;
            app.system_proxy = SystemProxyState::Ours {
                port: app.active_mixed_port().get(),
            };
        }
        UiCommand::SelectProxy { group, node } => {
            if let Some(g) = app.proxies.proxies.get_mut(group) {
                g.now = Some(node.clone());
            }
        }
        UiCommand::ToggleRule { index, disabled } => {
            if let Some(r) = app.rules.rules.get_mut(*index) {
                r.extra.disabled = *disabled;
            }
        }
        UiCommand::ReorderRule { from, to } => {
            let len = app.rules.rules.len();
            if *from < len && *to < len && from != to {
                let item = app.rules.rules.remove(*from);
                app.rules.rules.insert(*to, item);
                for (i, r) in app.rules.rules.iter_mut().enumerate() {
                    r.index = i;
                }
            }
        }
        UiCommand::CloseConnection(id) => {
            app.connections.connections.retain(|c| &c.id != id);
        }
        UiCommand::CloseAllConnections => {
            app.connections.connections.clear();
        }
        UiCommand::SetAllowLan(v) => app.settings.allow_lan = *v,
        UiCommand::SetDnsMode(m) => app.settings.dns_mode = *m,
        UiCommand::SetDnsUpstream(u) => app.settings.dns_upstream = u.clone(),
        UiCommand::SetLogLevel(l) => app.settings.log_level = *l,
        UiCommand::SetLaunchAtLogin(v) => app.settings.launch_at_login = *v,
        UiCommand::SetAutoCheckAppUpdate(v) => app.settings.auto_check_app_update = *v,
        UiCommand::SetUpdateChannel(ch) => app.settings.update_channel = *ch,
        UiCommand::SwitchSubscription(id) => {
            app.settings.active_subscription_id = Some(id.clone());
        }
        UiCommand::DeleteSubscription(id) => {
            app.settings.subscriptions.retain(|s| &s.id != id);
            if app.settings.active_subscription_id.as_deref() == Some(id.as_str()) {
                app.settings.active_subscription_id =
                    app.settings.subscriptions.first().map(|s| s.id.clone());
            }
        }
        _ => {}
    }
}

impl UiState {
    #[must_use]
    pub fn new(app: AppState, bridge: Option<UiBridge>) -> Self {
        let dns_query_edit = TextEdit::new(&app.dns_query_draft);
        let port_edit = TextEdit::new(&app.port_draft);
        Self {
            app,
            bridge,
            desktop: None,
            menubar_only: false,
            theme_popover_open: false,
            toast_shown_at: None,
            pending_tray_sysproxy_toggle: false,
            pending_quit_for_update: false,
            proxy_search_edit: TextEdit::new(""),
            conn_search_edit: TextEdit::new(""),
            rule_search_edit: TextEdit::new(""),
            add_rule_edit: TextEdit::new(""),
            dns_query_edit,
            dns_search_edit: TextEdit::new(""),
            log_search_edit: TextEdit::new(""),
            port_edit,
            port_error: None,
            sub_name_edit: TextEdit::new(""),
            sub_source_edit: TextEdit::new(""),
            sub_form_error: None,
            empty_sub_url_edit: TextEdit::new(""),
        }
    }

    pub(crate) fn with_desktop(mut self, desktop: DesktopShell) -> Self {
        self.desktop = Some(desktop);
        self
    }

    pub fn dispatch(&mut self, cmd: UiCommand) {
        if matches!(
            cmd,
            UiCommand::ToggleSystemProxy | UiCommand::ForceTakeoverSystemProxy
        ) {
            self.pending_tray_sysproxy_toggle = false;
        }
        apply_optimistic_command(&mut self.app, &cmd);
        if let Some(bridge) = &self.bridge {
            let _ = bridge.command_tx.try_send(cmd);
        }
        self.sync_external_surfaces(false);
    }

    pub(crate) fn dispatch_from_tray_menu(&mut self, cmd: UiCommand) {
        if matches!(cmd, UiCommand::ToggleSystemProxy) {
            self.pending_tray_sysproxy_toggle = true;
        }
        apply_optimistic_command(&mut self.app, &cmd);
        if let Some(bridge) = &self.bridge {
            let _ = bridge.command_tx.try_send(cmd);
        }
        self.sync_external_surfaces(true);
    }

    /// Synchronizes the native menu bar icon/menu and, ONLY while visible, the floating popover.
    pub(crate) fn sync_external_surfaces(&self, force_tray_checks: bool) {
        native_tray::sync(&self.app, force_tray_checks);
        if let Some(desk) = &self.desktop
            && desk.popover_handle.is_visible()
        {
            let snapshot = self.app.clone();
            desk.popover_handle.update(move |p, _| {
                p.app = snapshot;
            });
        }
    }

    pub(crate) fn handle_tray_left_click(&mut self, rect: RawTrayRect) {
        let Some(desk) = &self.desktop else {
            return;
        };
        let action = desk
            .toggle_gate
            .lock()
            .map(|mut g| g.on_tray_left_down(Instant::now()))
            .unwrap_or(PopoverAction::None);

        match action {
            PopoverAction::None => {}
            PopoverAction::Hide => {
                desk.popover_handle.hide();
            }
            PopoverAction::Open => {
                let live_displays = native_tray::current_displays();
                let displays = if live_displays.is_empty() {
                    &desk.displays
                } else {
                    &live_displays
                };
                let anchor =
                    compute_popover_anchor(rect, displays, self.app.is_taking_over_traffic());
                let snapshot = self.app.clone();
                desk.popover_handle.update(move |p, _| {
                    p.app = snapshot;
                });
                desk.popover_handle.place(
                    DisplayTarget::Primary,
                    OverlayPlacement::Edge {
                        edge: ScreenEdge::Top,
                        margin: anchor.top_y,
                        align: Align::Start,
                        inset: anchor.left_x,
                    },
                );
                desk.popover_handle.open();
            }
        }
    }

    pub(crate) fn is_main_window_visible(&self) -> bool {
        self.desktop
            .as_ref()
            .is_some_and(|desk| desk.main_handle.is_visible())
    }

    pub(crate) fn is_popover_visible(&self) -> bool {
        self.desktop
            .as_ref()
            .is_some_and(|desk| desk.popover_handle.is_visible())
    }

    pub fn dismiss_sysproxy_takeover(&mut self) {
        self.app.sysproxy_takeover = None;
        self.sync_external_surfaces(false);
    }

    pub fn confirm_sysproxy_takeover(&mut self) {
        self.app.sysproxy_takeover = None;
        self.dispatch(UiCommand::ForceTakeoverSystemProxy);
    }

    /// Restores the Dock icon, optionally switches page, dismisses the popover, and focuses main.
    pub(crate) fn show_main_window(&mut self, target_page: Option<Page>) {
        if let Some(page) = target_page {
            self.go(page);
        }
        if let Some(desk) = &self.desktop {
            let dismiss = desk
                .toggle_gate
                .lock()
                .map(|mut g| g.on_explicit_dismiss())
                .unwrap_or(PopoverAction::Hide);
            if dismiss == PopoverAction::Hide || desk.popover_handle.is_visible() {
                desk.popover_handle.hide();
            }
            desk.main_handle.set_dock_icon(true);
            desk.main_handle.open();
        }
    }

    pub(crate) fn hide_dock_icon_for_close(&self) {
        if let Some(desk) = &self.desktop {
            desk.main_handle.set_dock_icon(false);
        }
    }

    pub fn show_toast(
        &mut self,
        level: ToastLevel,
        title: impl Into<String>,
        summary: Option<String>,
    ) {
        self.show_toast_with_detail(level, title, summary, None);
    }

    pub fn show_toast_with_detail(
        &mut self,
        level: ToastLevel,
        title: impl Into<String>,
        summary: Option<String>,
        detail: Option<String>,
    ) {
        self.app.toast = Some(ToastNotice::new(level, title, summary, detail));
        self.app.toast_details_open = false;
        self.toast_shown_at = Some(Instant::now());
    }

    pub fn maybe_auto_dismiss_toast(&mut self) -> bool {
        let Some(toast) = &self.app.toast else {
            self.toast_shown_at = None;
            return false;
        };
        if toast.level == ToastLevel::Error || self.app.toast_details_open {
            return false;
        }
        let shown = *self.toast_shown_at.get_or_insert_with(Instant::now);
        if shown.elapsed() >= TOAST_AUTO_DISMISS {
            self.app.toast = None;
            self.toast_shown_at = None;
            return true;
        }
        false
    }

    pub fn has_auto_dismissing_toast(&self) -> bool {
        self.app
            .toast
            .as_ref()
            .is_some_and(|t| t.level != ToastLevel::Error && !self.app.toast_details_open)
    }

    pub(crate) fn handle_tray_app_update_action(&mut self) {
        match self.app.app_update.clone() {
            AppUpdateStatus::ReadyToRestart { .. } => {
                self.dispatch(UiCommand::RestartToApplyAppUpdate);
            }
            AppUpdateStatus::ManualDownloadRequired { release_url, .. } => {
                self.dispatch(UiCommand::OpenAppReleasePage(release_url));
            }
            _ => {
                self.show_main_window(Some(Page::Settings));
                self.dispatch(UiCommand::CheckAppUpdate);
            }
        }
    }

    pub fn drain_backend_events(&mut self) -> bool {
        let mut changed = false;
        let mut takeover_required = false;
        let mut takeover_from_tray = false;
        let mut events = Vec::new();
        if let Some(bridge) = &self.bridge {
            while let Ok(ev) = bridge.event_rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            let sync_port = matches!(&ev, BackendEvent::Config(_) | BackendEvent::ActivePort(_));
            let is_toast = matches!(&ev, BackendEvent::Toast(_));
            let import_succeeded = matches!(
                &ev,
                BackendEvent::SubscriptionImportFinished { ok: true, .. }
            );
            match &ev {
                BackendEvent::SystemProxyTakeoverRequired(_) => {
                    takeover_required = true;
                    takeover_from_tray |= self.pending_tray_sysproxy_toggle;
                    self.pending_tray_sysproxy_toggle = false;
                }
                BackendEvent::SystemProxy(
                    SystemProxyState::Off | SystemProxyState::Ours { .. },
                ) => {
                    self.pending_tray_sysproxy_toggle = false;
                }
                BackendEvent::Toast(t)
                    if t.level == ToastLevel::Error
                        && matches!(t.title.as_str(), "切换系统代理失败" | "接管系统代理失败") =>
                {
                    self.pending_tray_sysproxy_toggle = false;
                }
                BackendEvent::RequestAppQuitForUpdate => {
                    self.pending_quit_for_update = true;
                }
                _ => {}
            }
            self.app.apply_event(ev);
            if sync_port {
                self.port_edit.replace_text(&self.app.port_draft);
                self.port_error = None;
            }
            if import_succeeded {
                self.empty_sub_url_edit.clear();
            }
            if is_toast {
                self.toast_shown_at = Some(Instant::now());
            }
            changed = true;
        }
        let takeover_active = takeover_required && self.app.sysproxy_takeover.is_some();
        if should_reveal_main_for_takeover(
            takeover_active,
            takeover_from_tray,
            self.is_main_window_visible(),
            self.is_popover_visible(),
        ) {
            self.show_main_window(Some(Page::Settings));
        }
        changed
    }

    pub fn resolve_dark(&self, system_dark: bool) -> bool {
        match self.app.settings.theme {
            ThemePreference::System => system_dark,
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
        }
    }

    pub fn go(&mut self, page: Page) {
        self.app.page = page;
        self.theme_popover_open = false;
        if page != Page::Connections {
            self.app.selected_conn_id = None;
        }
        if page != Page::Settings {
            self.port_error = None;
            self.sub_form_error = None;
        }
    }

    pub fn toggle_theme(&mut self, currently_dark: bool) {
        self.app.settings.theme = if currently_dark {
            ThemePreference::Light
        } else {
            ThemePreference::Dark
        };
        let settings = self.app.settings.clone();
        self.dispatch(UiCommand::SaveSettings(settings));
    }

    pub fn set_color_theme(&mut self, color_theme: ColorTheme) {
        self.app.settings.color_theme = color_theme;
        self.theme_popover_open = false;
        let settings = self.app.settings.clone();
        self.dispatch(UiCommand::SaveSettings(settings));
    }

    pub fn set_mode(&mut self, mode: OutboundMode) {
        self.dispatch(UiCommand::SetMode(mode));
    }
}

/// Decides whether a system-proxy takeover confirmation should focus and reveal the main window.
///
/// Rune's `AppHandle::is_visible()` treats minimized and occluded windows as visible, so a conflict
/// triggered from the native tray context menu must activate the main window unless the floating
/// popover is already visible to show the inline banner.
#[must_use]
pub(crate) fn should_reveal_main_for_takeover(
    takeover_active: bool,
    from_tray_menu: bool,
    main_visible: bool,
    popover_visible: bool,
) -> bool {
    takeover_active && !popover_visible && (!main_visible || from_tray_menu)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use std::sync::mpsc;

    use meowoo_model::{SystemProxyConflictKind, SystemProxyTakeoverPrompt, ThemePreference};

    use super::*;

    #[test]
    fn takeover_reveal_policy_activates_minimized_or_occluded_main_for_tray_triggers() {
        // Tray menu trigger while main window is minimized/occluded (is_visible() == true) MUST reveal.
        assert!(should_reveal_main_for_takeover(true, true, true, false));
        // Main window hidden/closed -> reveal regardless of trigger.
        assert!(should_reveal_main_for_takeover(true, false, false, false));
        assert!(should_reveal_main_for_takeover(true, true, false, false));
        // Popover visible -> show inline takeover banner without switching to main window.
        assert!(!should_reveal_main_for_takeover(true, true, false, true));
        assert!(!should_reveal_main_for_takeover(true, false, true, true));
        // Direct click inside visible main window -> stay on current page with floating card.
        assert!(!should_reveal_main_for_takeover(true, false, true, false));
        // Same-batch resolution cleared prompt -> never reveal empty settings page.
        assert!(!should_reveal_main_for_takeover(false, true, false, false));
    }

    #[test]
    fn tray_pending_flag_survives_other_app_poll_and_clears_on_resolution() {
        let (cmd_tx, _cmd_rx) = mpsc::sync_channel::<UiCommand>(16);
        let (ev_tx, ev_rx) = mpsc::sync_channel::<BackendEvent>(16);
        let bridge = UiBridge {
            command_tx: cmd_tx,
            event_rx: ev_rx,
            on_waker_ready: None,
            on_ready: None,
            on_quit: None,
        };
        let mut ui = UiState::new(
            AppState::demo_fixture(ThemePreference::Dark, false),
            Some(bridge),
        );

        ui.dispatch_from_tray_menu(UiCommand::ToggleSystemProxy);
        assert!(ui.pending_tray_sysproxy_toggle);

        // Preceding OtherApp event (from 4s poll or toggle handler) must NOT clear pending flag.
        ev_tx
            .send(BackendEvent::SystemProxy(SystemProxyState::OtherApp {
                endpoint: "127.0.0.1:7890".into(),
            }))
            .expect("send other app");
        ui.drain_backend_events();
        assert!(ui.pending_tray_sysproxy_toggle);

        // Same batch containing TakeoverRequired followed by Ours leaves sysproxy_takeover empty
        // and consumes the pending tray flag without switching page.
        ui.app.page = Page::Overview;
        ev_tx
            .send(BackendEvent::SystemProxyTakeoverRequired(
                SystemProxyTakeoverPrompt {
                    endpoint: "127.0.0.1:7890".into(),
                    our_port: 17890,
                    kind: SystemProxyConflictKind::ActiveLocalProxy,
                },
            ))
            .expect("send takeover");
        ev_tx
            .send(BackendEvent::SystemProxy(SystemProxyState::Ours {
                port: 17890,
            }))
            .expect("send ours");
        ui.drain_backend_events();
        assert!(!ui.pending_tray_sysproxy_toggle);
        assert!(ui.app.sysproxy_takeover.is_none());
        assert_eq!(ui.app.page, Page::Overview);
    }
}
