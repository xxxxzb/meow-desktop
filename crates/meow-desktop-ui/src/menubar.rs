//! Menu bar flyout (340pt precision-instrument popover matching `menubar.html`).

use std::sync::Arc;

use meow_desktop_model::format::{format_bytes, format_rate};
use meow_desktop_model::{AppState, OutboundMode, Page, ThemePreference, UiCommand};
use rune::{Color, Cursor, Cx, El, SystemMaterial, Tx, col, el, icon, row, text};

use crate::chart::mini_sparkline;
use crate::icons;
use crate::state::{UiState, apply_optimistic_command};
use crate::theme::{FLYOUT_WIDTH, Palette, mono, sans};
use crate::widgets::{
    brand_mark, country_badge_box, pill, progress_bar, seg_container, seg_item_for,
    switch_control_for,
};

/// Surface host for [`flyout_card`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutSurface {
    /// Standalone macOS non-activating `NSPanel` with native vibrancy and window shadow.
    NativePopover,
    /// Offscreen / headless scene preview centered in a canvas (`--scene menubar*`).
    ScenePreview,
}

/// Action emitted by the standalone menubar popover window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PopoverEvent {
    Command(UiCommand),
    OpenPage(Page),
    Dismiss,
    FocusLost,
    Quit,
}

pub type PopoverEventHandler = Arc<dyn Fn(PopoverEvent) + Send + Sync>;

/// Independent state for the floating `"menubar-popover"` Rune window.
pub struct PopoverState {
    pub app: AppState,
    on_event: Option<PopoverEventHandler>,
}

impl PopoverState {
    #[must_use]
    pub fn new(app: AppState, on_event: Option<PopoverEventHandler>) -> Self {
        Self { app, on_event }
    }

    #[must_use]
    pub fn resolve_dark(&self, system_dark: bool) -> bool {
        match self.app.settings.theme {
            ThemePreference::System => system_dark,
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
        }
    }

    pub fn emit(&self, event: PopoverEvent) {
        if let Some(handler) = &self.on_event {
            handler(event);
        }
    }
}

/// Shared interface allowing both [`PopoverState`] and [`UiState`] (`--scene menubar*`) to
/// render the exact same [`flyout_card`] tree.
pub(crate) trait FlyoutTarget: 'static {
    fn app_state(&self) -> &AppState;
    fn dispatch_command(&mut self, cmd: UiCommand);
    fn open_page(&mut self, page: Page);
    fn request_quit(&mut self, tx: &mut Tx);
}

impl FlyoutTarget for UiState {
    fn app_state(&self) -> &AppState {
        &self.app
    }

    fn dispatch_command(&mut self, cmd: UiCommand) {
        self.dispatch(cmd);
    }

    fn open_page(&mut self, page: Page) {
        self.go(page);
    }

    fn request_quit(&mut self, tx: &mut Tx) {
        self.dispatch(UiCommand::Quit);
        tx.quit();
    }
}

impl FlyoutTarget for PopoverState {
    fn app_state(&self) -> &AppState {
        &self.app
    }

    fn dispatch_command(&mut self, cmd: UiCommand) {
        apply_optimistic_command(&mut self.app, &cmd);
        self.emit(PopoverEvent::Command(cmd));
    }

    fn open_page(&mut self, page: Page) {
        self.emit(PopoverEvent::OpenPage(page));
    }

    fn request_quit(&mut self, tx: &mut Tx) {
        self.emit(PopoverEvent::Quit);
        tx.quit();
    }
}

/// Root view for the standalone `"menubar-popover"` window (no `h_full()` so
/// `fit_content_height()` tracks the active/inactive card height automatically).
pub fn popover_view(s: &PopoverState, cx: &mut Cx<PopoverState>) -> El {
    let dark = s.resolve_dark(cx.system_dark());
    let p = Palette::of(dark);
    flyout_card(s, p, FlyoutSurface::NativePopover)
}

pub(crate) fn flyout_card<S: FlyoutTarget>(s: &S, p: Palette, surface: FlyoutSurface) -> El {
    let app = s.app_state();
    let taking_over = app.is_taking_over_traffic();
    let exit = app.resolved_exit();
    let (down_num, down_unit) = format_rate(app.current_down_bps);
    let (up_num, up_unit) = format_rate(app.current_up_bps);

    let status_dot =
        el().size(6.0, 6.0)
            .radius(3.0)
            .fill(if taking_over { p.good } else { p.ink3 });
    let status_text = if taking_over {
        format!("正在接管流量 · {}模式", app.mode.label())
    } else if app.core_status.is_running() {
        "未接管流量 · 代理已关闭".into()
    } else {
        app.core_status.status_label().into()
    };

    let header = row()
        .w_full()
        .items_center()
        .gap(10.0)
        .child(brand_mark(p, 26.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text("Meow").font(sans(13.0, 600.0)).color(p.ink))
                .child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(status_dot)
                        .child(text(status_text).font(sans(11.0, 400.0)).color(p.ink2)),
                ),
        )
        .child(
            row()
                .gap(2.0)
                .child(
                    el().key("mb-open-win")
                        .size(28.0, 28.0)
                        .radius(7.0)
                        .hover(p.nav_hover)
                        .cursor(Cursor::Pointer)
                        .center()
                        .on_press(|st: &mut S| {
                            st.open_page(Page::Overview);
                        })
                        .child(icon(&icons::WINDOW_ICON, 15.0).color(p.ink2)),
                )
                .child(
                    el().key("mb-open-settings")
                        .size(28.0, 28.0)
                        .radius(7.0)
                        .hover(p.nav_hover)
                        .cursor(Cursor::Pointer)
                        .center()
                        .on_press(|st: &mut S| {
                            st.open_page(Page::Settings);
                        })
                        .child(icon(&icons::SETTINGS, 15.0).color(p.ink2)),
                ),
        );

    let chain_sub = if exit.route_hops.len() > 2 {
        let mid = &exit.route_hops[1..exit.route_hops.len() - 1];
        format!("{} · {}", mid.join(" › "), exit.subtitle)
    } else {
        exit.subtitle.clone()
    };

    let mut hero_top = row()
        .w_full()
        .items_center()
        .gap(10.0)
        .child(country_badge_box(&exit.badge, taking_over, true, p))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(&exit.name)
                        .font(sans(15.0, 600.0))
                        .color(p.ink)
                        .truncate(),
                )
                .child(
                    text(chain_sub)
                        .font(sans(11.0, 400.0))
                        .color(p.ink3)
                        .truncate(),
                ),
        );
    if let Some(ms) = exit.delay_ms {
        hero_top = hero_top.child(pill(format!("{ms} ms"), p.good, p.good_soft, true));
    }

    let mut hero = col()
        .w_full()
        .padding(14.0)
        .gap(12.0)
        .radius(12.0)
        .fill(p.pop_tile)
        .border(1.0, p.line2)
        .child(hero_top);

    if taking_over {
        let down_vec: Vec<u64> = app.down_history.iter().copied().collect();
        let up_vec: Vec<u64> = app.up_history.iter().copied().collect();
        hero = hero
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .child(
                        col()
                            .grow(1.0)
                            .gap(4.0)
                            .child(
                                row()
                                    .items_center()
                                    .gap(4.0)
                                    .child(icon(&icons::ARROW_DOWN, 12.0).color(p.accent))
                                    .child(text("下载").font(sans(11.0, 400.0)).color(p.accent)),
                            )
                            .child(
                                row()
                                    .items_end()
                                    .gap(4.0)
                                    .child(
                                        text(down_num)
                                            .font(mono(22.0, 500.0).lh(24.0))
                                            .color(p.ink),
                                    )
                                    .child(
                                        text(down_unit)
                                            .font(sans(11.0, 400.0))
                                            .color(p.ink2)
                                            .pb(2.0),
                                    ),
                            ),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .gap(4.0)
                            .child(
                                row()
                                    .items_center()
                                    .gap(4.0)
                                    .child(icon(&icons::ARROW_UP, 12.0).color(p.ink3))
                                    .child(text("上传").font(sans(11.0, 400.0)).color(p.ink3)),
                            )
                            .child(
                                row()
                                    .items_end()
                                    .gap(4.0)
                                    .child(
                                        text(up_num).font(mono(22.0, 500.0).lh(24.0)).color(p.ink),
                                    )
                                    .child(
                                        text(up_unit).font(sans(11.0, 400.0)).color(p.ink2).pb(2.0),
                                    ),
                            ),
                    ),
            )
            .child(mini_sparkline(&down_vec, &up_vec, p));
    } else {
        hero = hero.child(
            col()
                .w_full()
                .min_w(0.0)
                .pt(12.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.line)
                .child(
                    text("流量现在不经过 Meow。打开下面的系统代理或 TUN，应用就会从这个出口上网。")
                        .font(sans(12.0, 400.0).lh(18.0))
                        .color(p.ink2)
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }

    let sys_on = app.system_proxy.is_ours();
    let tun_on = app.tun_status.is_active();

    let tile = |key: &str,
                ic: &'static rune::Icon,
                title: &str,
                sub: String,
                on: bool,
                on_press: fn(&mut S)| {
        col()
            .key(key)
            .grow(1.0)
            .min_w(0.0)
            .padding(12.0)
            .gap(10.0)
            .radius(12.0)
            .fill(p.pop_tile)
            .hover(p.pop_tile_hover)
            .border(1.0, p.line2)
            .cursor(Cursor::Pointer)
            .on_press(on_press)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        el().size(28.0, 28.0)
                            .radius(14.0)
                            .fill(if on { p.accent_fill } else { p.tag_bg })
                            .center()
                            .child(icon(ic, 14.0).color(if on { p.accent_ink } else { p.ink2 })),
                    )
                    .child(switch_control_for(
                        format!("{key}-sw"),
                        on,
                        true,
                        p,
                        on_press,
                    )),
            )
            .child(
                col()
                    .gap(2.0)
                    .child(text(title).font(sans(13.0, 500.0)).color(p.ink))
                    .child(text(sub).font(sans(11.0, 400.0)).color(p.ink3)),
            )
    };

    let tiles = row()
        .w_full()
        .gap(8.0)
        .child(tile(
            "mb-sysproxy",
            &icons::PROXIES,
            "系统代理",
            format!("端口 {}", app.settings.mixed_port),
            sys_on,
            |st: &mut S| st.dispatch_command(UiCommand::ToggleSystemProxy),
        ))
        .child(tile(
            "mb-tun",
            &icons::SHIELD,
            "TUN 模式",
            "接管全部应用".into(),
            tun_on,
            |st: &mut S| st.dispatch_command(UiCommand::ToggleTun),
        ));

    let mode_seg = seg_container(
        p,
        vec![
            seg_item_for(
                "mb-mode-rule",
                "规则",
                app.mode == OutboundMode::Rule,
                p,
                |st: &mut S| {
                    st.dispatch_command(UiCommand::SetMode(OutboundMode::Rule));
                },
            )
            .grow(1.0),
            seg_item_for(
                "mb-mode-global",
                "全局",
                app.mode == OutboundMode::Global,
                p,
                |st: &mut S| {
                    st.dispatch_command(UiCommand::SetMode(OutboundMode::Global));
                },
            )
            .grow(1.0),
            seg_item_for(
                "mb-mode-direct",
                "直连",
                app.mode == OutboundMode::Direct,
                p,
                |st: &mut S| {
                    st.dispatch_command(UiCommand::SetMode(OutboundMode::Direct));
                },
            )
            .grow(1.0),
        ],
    )
    .w_full();

    let primary_group = app
        .primary_group_name()
        .unwrap_or_else(|| "节点选择".into());
    let quick_nodes = app.quick_switch_nodes();
    let quick_rows: Vec<El> = quick_nodes
        .into_iter()
        .map(|node| {
            let g = primary_group.clone();
            let n = node.name.clone();
            let lat_color = match node.delay_ms {
                Some(ms) if ms < 100 => p.good,
                Some(ms) if ms < 180 => p.warn,
                Some(_) => p.bad,
                None => p.ink3,
            };
            let lat_str = node
                .delay_ms
                .map_or_else(|| "—".into(), |ms| format!("{ms} ms"));

            let badge_el = if node.is_group {
                el().size(24.0, 17.0)
                    .radius(4.0)
                    .fill(p.tag_bg)
                    .border(1.0, p.line2)
                    .center()
                    .child(icon(&icons::BOLT, 11.0).color(p.accent))
            } else {
                el().size(24.0, 17.0)
                    .radius(4.0)
                    .fill(p.tag_bg)
                    .border(1.0, p.line2)
                    .center()
                    .child(text(&node.badge).font(mono(9.0, 600.0)).color(p.ink2))
            };

            row()
                .key(format!("mb-node-{}", node.name))
                .w_full()
                .h(34.0)
                .px(8.0)
                .radius(8.0)
                .gap(8.0)
                .items_center()
                .hover(p.nav_hover)
                .cursor(Cursor::Pointer)
                .on_press(move |st: &mut S| {
                    st.dispatch_command(UiCommand::SelectProxy {
                        group: g.clone(),
                        node: n.clone(),
                    });
                })
                .child(el().w(14.0).center().child(if node.selected {
                    icon(&icons::CHECK, 12.0).color(p.accent)
                } else {
                    el()
                }))
                .child(badge_el)
                .child(
                    text(&node.name)
                        .font(sans(13.0, if node.selected { 500.0 } else { 400.0 }))
                        .color(p.ink)
                        .truncate(),
                )
                .child(
                    text(node.subtitle.as_deref().unwrap_or(""))
                        .font(sans(11.0, 400.0))
                        .color(p.ink3)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(text(lat_str).font(mono(11.0, 400.0)).color(lat_color))
        })
        .collect();

    let quick_section = col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .px(4.0)
                .pb(2.0)
                .gap(8.0)
                .items_center()
                .justify_between()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .items_center()
                        .gap(4.0)
                        .child(text("快速切换").font(sans(11.0, 400.0)).color(p.ink3))
                        .child(
                            text(&primary_group)
                                .font(sans(11.0, 500.0))
                                .color(p.ink2)
                                .truncate()
                                .min_w(0.0),
                        ),
                )
                .child(
                    row()
                        .key("mb-all-nodes")
                        .items_center()
                        .gap(2.0)
                        .cursor(Cursor::Pointer)
                        .on_press(|st: &mut S| {
                            st.open_page(Page::Proxies);
                        })
                        .child(text("全部节点").font(sans(11.0, 400.0)).color(p.ink2))
                        .child(icon(&icons::CHEVRON_RIGHT, 12.0).color(p.ink3)),
                ),
        )
        .child(col().w_full().gap(1.0).children(quick_rows));

    let active_sub = app
        .settings
        .active_subscription_id
        .as_deref()
        .and_then(|id| app.settings.subscriptions.iter().find(|sub| sub.id == id));

    let mut footer = col().w_full().gap(2.0);
    if let Some(sub) = active_sub {
        let usage_el = if let (Some(u), Some(t)) = (sub.used_bytes, sub.total_bytes) {
            let ratio = if t > 0 { u as f32 / t as f32 } else { 0.0 };
            row()
                .items_center()
                .gap(8.0)
                .child(progress_bar(ratio, 48.0, false, p))
                .child(
                    text(compact_quota(u, t))
                        .font(mono(11.0, 400.0))
                        .color(p.ink3)
                        .group_color(p.accent_ink.alpha(0.75)),
                )
        } else {
            el()
        };
        footer = footer.child(
            row()
                .key("mb-sub-item")
                .w_full()
                .h(30.0)
                .px(8.0)
                .gap(10.0)
                .radius(7.0)
                .items_center()
                .justify_between()
                .hover_group()
                .hover(p.accent_fill)
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut S| {
                    st.open_page(Page::Settings);
                })
                .child(
                    text(format!("订阅 {}", sub.name))
                        .font(sans(12.5, 400.0))
                        .color(p.ink)
                        .group_color(p.accent_ink)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(usage_el),
        );
    }

    footer = footer
        .child(
            row()
                .key("mb-open-main")
                .w_full()
                .h(30.0)
                .px(8.0)
                .radius(7.0)
                .items_center()
                .justify_between()
                .hover_group()
                .hover(p.accent_fill)
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut S| {
                    st.open_page(Page::Overview);
                })
                .child(
                    text("打开 Meow")
                        .font(sans(13.0, 400.0))
                        .color(p.ink)
                        .group_color(p.accent_ink),
                )
                .child(
                    text("⌘O")
                        .font(sans(12.0, 400.0))
                        .color(p.ink3)
                        .group_color(p.accent_ink.alpha(0.75)),
                ),
        )
        .child(
            row()
                .key("mb-quit")
                .w_full()
                .h(30.0)
                .px(8.0)
                .radius(7.0)
                .items_center()
                .justify_between()
                .hover_group()
                .hover(p.accent_fill)
                .cursor(Cursor::Pointer)
                .on_press_tx(|st: &mut S, tx| {
                    st.request_quit(tx);
                })
                .child(
                    text("退出")
                        .font(sans(13.0, 400.0))
                        .color(p.ink)
                        .group_color(p.accent_ink),
                )
                .child(
                    text("⌘Q")
                        .font(sans(12.0, 400.0))
                        .color(p.ink3)
                        .group_color(p.accent_ink.alpha(0.75)),
                ),
        );

    let card_el = col()
        .key("menubar-flyout")
        .w(FLYOUT_WIDTH)
        .padding(14.0)
        .gap(12.0)
        .radius(14.0)
        .fill(match surface {
            FlyoutSurface::NativePopover => p.pop.alpha(if p.dark { 0.86 } else { 0.84 }),
            FlyoutSurface::ScenePreview => p.pop,
        })
        .border(1.0, p.line2)
        .child(header)
        .child(hero)
        .child(tiles)
        .child(mode_seg)
        .child(quick_section)
        .child(el().w_full().h(1.0).fill(p.line))
        .child(footer);

    match surface {
        // Rune skips `.fill()` on a `SystemMaterial` element, so keep the vibrancy layer
        // on the outer wrapper and composite the theme tint on `card_el` inside it.
        FlyoutSurface::NativePopover => el()
            .w(FLYOUT_WIDTH)
            .radius(14.0)
            .system_material(SystemMaterial::Popover)
            .child(card_el),
        FlyoutSurface::ScenePreview => card_el.shadow(
            18.0,
            48.0,
            Color::BLACK.alpha(if p.dark { 0.65 } else { 0.25 }),
        ),
    }
}

fn compact_quota(used: u64, total: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    if total >= 1024 * 1024 * 1024 {
        let u_gb = used as f64 / GB;
        let t_gb = total as f64 / GB;
        let t_str = if (t_gb - t_gb.round()).abs() < 0.05 {
            format!("{:.0}", t_gb.round())
        } else {
            format!("{t_gb:.1}")
        };
        format!("{u_gb:.1} / {t_str} GB")
    } else {
        format!("{} / {}", format_bytes(used), format_bytes(total))
    }
}
