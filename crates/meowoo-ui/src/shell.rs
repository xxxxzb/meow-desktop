//! Main window shell: 224pt sidebar + 52pt toolbar + scrollable content + drawer + toast.

use meowoo_model::format::{format_count, format_rate_inline, format_uptime};
use meowoo_model::{
    AppUpdateStatus, CompatibilityStatus, CoreStatus, OutboundMode, Page, UiCommand,
};
use rune::{Cursor, Cx, El, ScrollSpec, col, el, icon, row, text};

use crate::icons;
use crate::menubar;
use crate::pages;
use crate::state::UiState;
use crate::theme::{Palette, SIDEBAR_WIDTH, TOOLBAR_HEIGHT, mono, motion, sans};
use crate::widgets::{
    brand_mark, seg_container, seg_item, switch_control, sysproxy_takeover_card, toast_card,
};

pub fn view(s: &UiState, cx: &mut Cx<UiState>) -> El {
    let dark = s.resolve_dark(cx.system_dark());
    let p = Palette::of(dark);

    if s.menubar_only {
        return el()
            .key("menubar-scene-root")
            .w_full()
            .h_full()
            .fill(p.win)
            .center()
            .child(menubar::flyout_card(
                s,
                p,
                menubar::FlyoutSurface::ScenePreview,
            ));
    }

    let content_size = cx.layout_size("content-scroll").unwrap_or([1056.0, 768.0]);
    let content_w = content_size[0];
    let content_h = content_size[1];

    let page_body = match s.app.page {
        Page::Overview => pages::overview::view(s, p),
        Page::Proxies => pages::proxies::view(s, p, content_w, content_h),
        Page::Connections => pages::connections::view(s, p),
        Page::Rules => pages::rules::view(s, p, content_w),
        Page::Dns => pages::dns::view(s, p),
        Page::Logs => pages::logs::view(s, p),
        Page::Settings => pages::settings::view(s, p),
    };

    // Pages that manage their own bounded `El::clip_fade` list viewport sit inside a non-scrolling
    // flex container so Rune never nests two vertical scroll viewports (avoiding wheel trapping).
    let self_scrolling_list_page =
        matches!(s.app.page, Page::Connections | Page::Logs | Page::Rules);
    let content_area = if self_scrolling_list_page {
        col()
            .key("content-scroll")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .child(
                el().key(format!("page-{:?}", s.app.page))
                    .w_full()
                    .h_full()
                    .min_h(0.0)
                    .padding(24.0)
                    .child(page_body),
            )
    } else {
        col()
            .key("content-scroll")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(
                el().key(format!("page-{:?}", s.app.page))
                    .w_full()
                    .padding(24.0)
                    .child(page_body),
            )
    };

    let main_col = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .child(toolbar(s, p, dark))
        .child(content_area);

    let mut root = row()
        .key("window-root")
        .w_full()
        .h_full()
        .fill(p.win)
        .child(sidebar(s, p))
        .child(main_col);

    // Connection slide-over drawer with click-to-dismiss scrim
    if s.app.page == Page::Connections
        && let Some(drawer) = pages::connections::detail_drawer(s, p)
    {
        root = root.child(
            el().absolute(SIDEBAR_WIDTH, TOOLBAR_HEIGHT)
                .w_full()
                .h_full()
                .pr(SIDEBAR_WIDTH)
                .pb(TOOLBAR_HEIGHT)
                .child(
                    row()
                        .w_full()
                        .h_full()
                        .child(
                            el().key("drawer-scrim")
                                .grow(1.0)
                                .h_full()
                                .fill(p.shadow_color(if p.dark { 0.45 } else { 0.18 }))
                                .on_press(|st: &mut UiState| {
                                    st.app.selected_conn_id = None;
                                }),
                        )
                        .child(drawer),
                ),
        );
    }

    // Floating single-slot notice at bottom-right (takeover confirmation takes precedence over toast)
    if let Some(notice) = sysproxy_takeover_card(s, p).or_else(|| toast_card(s, p)) {
        root = root.child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .padding(20.0)
                .child(
                    col()
                        .w_full()
                        .h_full()
                        .justify_end()
                        .items_end()
                        .child(notice),
                ),
        );
    }

    root
}

fn sidebar(s: &UiState, p: Palette) -> El {
    let ver = s.app.core_version_display();
    let ver_label = match s.app.core_compatibility {
        CompatibilityStatus::UnverifiedHigher => format!("meow-rs {ver} · 未验证"),
        _ => format!("meow-rs {ver}"),
    };

    let nav_btn = |page: Page, ic: &'static rune::Icon, badge: Option<String>| {
        let active = s.app.page == page;
        let mut r = row()
            .key(format!("nav-{page:?}"))
            .w_full()
            .h(34.0)
            .px(10.0)
            .radius(6.0)
            .items_center()
            .gap(10.0)
            .motion(motion::CONTROL)
            .cursor(Cursor::Pointer)
            .on_press(move |st: &mut UiState| st.go(page))
            .child(icon(ic, 16.0).color(if active { p.accent } else { p.ink2 }))
            .child(
                text(page.title())
                    .font(sans(13.0, 500.0))
                    .color(if active { p.ink } else { p.ink2 })
                    .grow(1.0),
            );
        if let Some(b) = badge {
            r = r.child(text(b).font(mono(11.0, 400.0)).color(p.ink3));
        }
        if active {
            r = r.fill(p.nav_active).child(
                el().key("nav-active-indicator")
                    .matched("main:sidebar-indicator")
                    .motion(motion::INDICATOR)
                    .size(2.5, 16.0)
                    .radius(1.25)
                    .fill(p.accent_fill)
                    .absolute(0.0, 9.0)
                    .a11y_hidden(),
            );
        } else {
            r = r.hover(p.nav_hover);
        }
        r
    };

    let leaf_count = s.app.proxies.leaf_node_count();
    let conn_count = s.app.connections.connections.len();
    let rule_count = s.app.rules.rules.len();

    let nav_group = col()
        .w_full()
        .gap(2.0)
        .child(nav_btn(Page::Overview, &icons::OVERVIEW, None))
        .child(nav_btn(
            Page::Proxies,
            &icons::PROXIES,
            (leaf_count > 0).then(|| format_count(leaf_count as u64)),
        ))
        .child(nav_btn(
            Page::Connections,
            &icons::CONNECTIONS,
            (conn_count > 0).then(|| format_count(conn_count as u64)),
        ))
        .child(
            text("工具")
                .font(sans(11.0, 400.0))
                .color(p.ink3)
                .pt(14.0)
                .pb(6.0)
                .pl(10.0),
        )
        .child(nav_btn(
            Page::Rules,
            &icons::RULES,
            (rule_count > 0).then(|| format_count(rule_count as u64)),
        ))
        .child(nav_btn(Page::Dns, &icons::DNS, None))
        .child(nav_btn(Page::Logs, &icons::LOGS, None))
        .child(
            text("偏好")
                .font(sans(11.0, 400.0))
                .color(p.ink3)
                .pt(14.0)
                .pb(6.0)
                .pl(10.0),
        )
        .child(nav_btn(Page::Settings, &icons::SETTINGS, None));

    let dot_color = match &s.app.core_status {
        CoreStatus::Running { .. } => p.good,
        CoreStatus::Starting { .. }
        | CoreStatus::Backoff { .. }
        | CoreStatus::Upgrading { .. }
        | CoreStatus::RollingBack { .. } => p.warn,
        CoreStatus::GaveUp { .. } => p.bad,
        CoreStatus::Stopped => p.ink3,
    };

    let core_card = col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(p.card_top)
        .border(1.0, p.line)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(el().size(6.0, 6.0).radius(3.0).fill(dot_color))
                .child(
                    text(s.app.core_status.status_label())
                        .font(sans(12.0, 400.0))
                        .color(p.ink2)
                        .grow(1.0),
                )
                .child(
                    text(format_uptime(s.app.uptime_secs))
                        .font(mono(11.0, 400.0))
                        .color(p.ink3),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(10.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.line)
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text("下载").font(sans(11.0, 400.0)).color(p.ink3))
                        .child(
                            text(format_rate_inline(s.app.current_down_bps))
                                .font(mono(12.0, 500.0))
                                .color(p.ink),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(text("上传").font(sans(11.0, 400.0)).color(p.ink3))
                        .child(
                            text(format_rate_inline(s.app.current_up_bps))
                                .font(mono(12.0, 500.0))
                                .color(p.ink),
                        ),
                ),
        );

    let update_pill = match &s.app.app_update {
        AppUpdateStatus::ReadyToRestart { version, .. } => Some(
            row()
                .key("sb-app-update-pill")
                .w_full()
                .h(32.0)
                .px(10.0)
                .mb(8.0)
                .gap(8.0)
                .radius(8.0)
                .items_center()
                .fill(p.accent_soft)
                .border(1.0, p.accent_line)
                .hover(p.nav_active)
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut UiState| st.go(Page::Settings))
                .child(el().size(6.0, 6.0).radius(3.0).fill(p.accent_fill))
                .child(
                    text(format!("v{version} 更新就绪"))
                        .font(sans(12.0, 500.0))
                        .color(p.accent_text)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(icon(&icons::CHEVRON_RIGHT, 12.0).color(p.accent_text)),
        ),
        AppUpdateStatus::ManualDownloadRequired { version, .. } => Some(
            row()
                .key("sb-app-update-pill")
                .w_full()
                .h(32.0)
                .px(10.0)
                .mb(8.0)
                .gap(8.0)
                .radius(8.0)
                .items_center()
                .fill(p.warn_soft)
                .border(1.0, p.warn.alpha(0.45))
                .hover(p.nav_active)
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut UiState| st.go(Page::Settings))
                .child(el().size(6.0, 6.0).radius(3.0).fill(p.warn))
                .child(
                    text(format!("发现新版本 v{version}"))
                        .font(sans(12.0, 500.0))
                        .color(p.warn_ink)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(icon(&icons::CHEVRON_RIGHT, 12.0).color(p.warn_ink)),
        ),
        _ => None,
    };

    let mut side = col()
        .w(SIDEBAR_WIDTH)
        .h_full()
        .px(12.0)
        .pb(12.0)
        .gradient(p.side_top, p.side_bot)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line)
        .child(el().w_full().h(46.0).window_drag())
        .child(
            row()
                .w_full()
                .px(8.0)
                .pt(6.0)
                .pb(16.0)
                .items_center()
                .gap(10.0)
                .child(brand_mark(p, 28.0))
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Meowoo").font(sans(15.0, 600.0)).color(p.ink))
                        .child(text(ver_label).font(sans(11.0, 400.0)).color(p.ink3)),
                ),
        )
        .child(nav_group)
        .child(el().grow(1.0));
    if let Some(pill_el) = update_pill {
        side = side.child(pill_el);
    }
    side.child(core_card)
}

fn toolbar(s: &UiState, p: Palette, dark: bool) -> El {
    let subtitle = match s.app.page {
        Page::Overview => {
            if s.app.core_status.is_running() {
                format!("一切正常 · {}模式运行中", s.app.mode.label())
            } else {
                s.app.core_status.status_label().into()
            }
        }
        Page::Proxies => {
            let leaf_count = s.app.proxies.leaf_node_count();
            if leaf_count == 0 {
                "尚未添加节点 · 流量全部直连".into()
            } else {
                format!(
                    "{} 个策略组 · {} 个节点",
                    s.app.proxies.visible_groups().len(),
                    leaf_count
                )
            }
        }
        Page::Connections => {
            if s.app.conn_paused {
                "已暂停更新".into()
            } else {
                "实时更新".into()
            }
        }
        Page::Rules => "自上而下匹配，命中第一条即停止".into(),
        Page::Dns => format!("{} · 加密上游", s.app.settings.dns_mode.label()),
        Page::Logs => "内核实时输出".into(),
        Page::Settings => String::new(),
    };

    let mode_seg = seg_container(
        "main:mode-seg",
        p,
        vec![
            seg_item(
                "tb-rule",
                "规则",
                s.app.mode == OutboundMode::Rule,
                p,
                |st| {
                    st.set_mode(OutboundMode::Rule);
                },
            ),
            seg_item(
                "tb-global",
                "全局",
                s.app.mode == OutboundMode::Global,
                p,
                |st| {
                    st.set_mode(OutboundMode::Global);
                },
            ),
            seg_item(
                "tb-direct",
                "直连",
                s.app.mode == OutboundMode::Direct,
                p,
                |st| {
                    st.set_mode(OutboundMode::Direct);
                },
            ),
        ],
    );

    let sys_on = s.app.system_proxy.is_ours();
    let sys_other = s.app.system_proxy.other_app_endpoint().is_some();

    let mut sysproxy_cluster = row().items_center().gap(8.0);
    if sys_other {
        sysproxy_cluster = sysproxy_cluster.child(
            el().key("tb-sysproxy-conflict-dot")
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(p.warn),
        );
    }
    sysproxy_cluster = sysproxy_cluster
        .child(text("系统代理").font(sans(12.0, 500.0)).color(p.ink2))
        .child(switch_control("tb-sysproxy", sys_on, false, p, |st| {
            st.dispatch(UiCommand::ToggleSystemProxy);
        }));

    row()
        .w_full()
        .h(TOOLBAR_HEIGHT)
        .px(24.0)
        .gap(12.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .window_drag()
        .child(
            text(s.app.page.title())
                .font(sans(15.0, 600.0))
                .color(p.ink),
        )
        .child(text(subtitle).font(sans(12.0, 400.0)).color(p.ink3))
        .child(el().grow(1.0))
        .child(mode_seg)
        .child(el().size(1.0, 20.0).fill(p.line2))
        .child(sysproxy_cluster)
        .child(el().size(1.0, 20.0).fill(p.line2))
        .child(
            el().key("tb-theme")
                .size(28.0, 28.0)
                .radius(7.0)
                .hover(p.nav_active)
                .cursor(Cursor::Pointer)
                .center()
                .on_press(move |st: &mut UiState| st.toggle_theme(dark))
                .child(icon(if dark { &icons::SUN } else { &icons::MOON }, 15.0).color(p.ink2)),
        )
}
