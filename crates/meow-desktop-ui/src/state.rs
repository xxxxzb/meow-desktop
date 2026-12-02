//! UI state wrapper (holds pure `AppState`, Rune `TextEdit` controllers, and backend bridge).

use std::sync::mpsc::{Receiver, SyncSender};
use std::time::{Duration, Instant};

use meow_desktop_model::{
    AppState, BackendEvent, OutboundMode, Page, ThemePreference, ToastLevel, ToastNotice, UiCommand,
};
use rune::TextEdit;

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

/// Top-level Rune window state.
pub struct UiState {
    pub app: AppState,
    pub bridge: Option<UiBridge>,
    /// Renders the standalone macOS menubar flyout scene when enabled (e.g. `--scene menubar`).
    pub menubar_only: bool,
    /// Optional floating preview of the menubar flyout inside the main window.
    pub show_menubar_preview: bool,
    /// Timestamp when the current toast appeared, used to auto-dismiss `Info`/`Success` notices.
    pub toast_shown_at: Option<Instant>,

    // Rune text-edit controllers synchronized with `app` filter/input fields.
    pub proxy_search_edit: TextEdit,
    pub conn_search_edit: TextEdit,
    pub rule_search_edit: TextEdit,
    pub add_rule_edit: TextEdit,
    pub dns_query_edit: TextEdit,
    pub dns_search_edit: TextEdit,
    pub log_search_edit: TextEdit,
    pub port_edit: TextEdit,
    pub sub_name_edit: TextEdit,
    pub sub_source_edit: TextEdit,
    pub empty_sub_url_edit: TextEdit,
}

impl UiState {
    #[must_use]
    pub fn new(app: AppState, bridge: Option<UiBridge>) -> Self {
        let dns_query_edit = TextEdit::new(&app.dns_query_draft);
        let port_edit = TextEdit::new(&app.port_draft);
        Self {
            app,
            bridge,
            menubar_only: false,
            show_menubar_preview: false,
            toast_shown_at: None,
            proxy_search_edit: TextEdit::new(""),
            conn_search_edit: TextEdit::new(""),
            rule_search_edit: TextEdit::new(""),
            add_rule_edit: TextEdit::new(""),
            dns_query_edit,
            dns_search_edit: TextEdit::new(""),
            log_search_edit: TextEdit::new(""),
            port_edit,
            sub_name_edit: TextEdit::new(""),
            sub_source_edit: TextEdit::new(""),
            empty_sub_url_edit: TextEdit::new(""),
        }
    }

    pub fn dispatch(&mut self, cmd: UiCommand) {
        // Optimistic local feedback for instant UI response in live & demo modes.
        match &cmd {
            UiCommand::SetMode(m) => self.app.mode = *m,
            UiCommand::SelectProxy { group, node } => {
                if let Some(g) = self.app.proxies.proxies.get_mut(group) {
                    g.now = Some(node.clone());
                }
            }
            UiCommand::ToggleRule { index, disabled } => {
                if let Some(r) = self.app.rules.rules.get_mut(*index) {
                    r.extra.disabled = *disabled;
                }
            }
            UiCommand::ReorderRule { from, to } => {
                let len = self.app.rules.rules.len();
                if *from < len && *to < len && from != to {
                    let item = self.app.rules.rules.remove(*from);
                    self.app.rules.rules.insert(*to, item);
                    for (i, r) in self.app.rules.rules.iter_mut().enumerate() {
                        r.index = i;
                    }
                }
            }
            UiCommand::CloseConnection(id) => {
                self.app.connections.connections.retain(|c| &c.id != id);
            }
            UiCommand::CloseAllConnections => {
                self.app.connections.connections.clear();
            }
            UiCommand::SetAllowLan(v) => self.app.settings.allow_lan = *v,
            UiCommand::SetDnsMode(m) => self.app.settings.dns_mode = *m,
            UiCommand::SetDnsUpstream(u) => self.app.settings.dns_upstream = u.clone(),
            UiCommand::SetLogLevel(l) => self.app.settings.log_level = *l,
            UiCommand::SetLaunchAtLogin(v) => self.app.settings.launch_at_login = *v,
            UiCommand::SetUpdateChannel(ch) => self.app.settings.update_channel = *ch,
            UiCommand::SwitchSubscription(id) => {
                self.app.settings.active_subscription_id = Some(id.clone());
            }
            UiCommand::DeleteSubscription(id) => {
                self.app.settings.subscriptions.retain(|s| &s.id != id);
                if self.app.settings.active_subscription_id.as_deref() == Some(id.as_str()) {
                    self.app.settings.active_subscription_id = self
                        .app
                        .settings
                        .subscriptions
                        .first()
                        .map(|s| s.id.clone());
                }
            }
            _ => {}
        }

        if let Some(bridge) = &self.bridge {
            let _ = bridge.command_tx.try_send(cmd);
        }
    }

    pub fn show_toast(
        &mut self,
        level: ToastLevel,
        title: impl Into<String>,
        detail: Option<String>,
    ) {
        self.app.toast = Some(ToastNotice {
            level,
            title: title.into(),
            detail,
        });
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

    pub fn drain_backend_events(&mut self) -> bool {
        let mut changed = false;
        let mut events = Vec::new();
        if let Some(bridge) = &self.bridge {
            while let Ok(ev) = bridge.event_rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            let sync_port = matches!(&ev, BackendEvent::Config(_));
            let is_toast = matches!(&ev, BackendEvent::Toast(_));
            let import_succeeded = matches!(
                &ev,
                BackendEvent::SubscriptionImportFinished { ok: true, .. }
            );
            self.app.apply_event(ev);
            if sync_port {
                self.port_edit.replace_text(&self.app.port_draft);
            }
            if import_succeeded {
                self.empty_sub_url_edit.clear();
            }
            if is_toast {
                self.toast_shown_at = Some(Instant::now());
            }
            changed = true;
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
        if page != Page::Connections {
            self.app.selected_conn_id = None;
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

    pub fn set_mode(&mut self, mode: OutboundMode) {
        self.dispatch(UiCommand::SetMode(mode));
    }
}
