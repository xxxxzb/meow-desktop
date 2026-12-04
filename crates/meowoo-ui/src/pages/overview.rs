//! Overview page: live throughput hero card + 60s/5m chart + 4 stats + exit card + rule hits + top hosts.

use std::collections::VecDeque;

use meowoo_model::format::{format_bytes, format_bytes_parts, format_rate};
use meowoo_model::{Page, TrafficWindow};
use rune::{El, MotionIntent, col, el, icon, memo, row, text};

use crate::chart::traffic_chart;
use crate::icons;
use crate::state::UiState;
use crate::theme::{Palette, mono, sans};
use crate::widgets::{
    app_avatar, button_ghost, card, country_badge_box, pill, progress_bar_fluid_colored,
    seg_container, seg_item,
};

/// Stable horizontal slot width for the Overview download rate column so digit-count shifts
/// across `B/s`, `KB/s`, and `MB/s` (up to 5-char numbers like `128.4 MB/s`) never push the
/// right-hand upload column sideways, while fitting within the 960x640 minimum window width.
const RATE_DOWN_COL_MIN_W: f32 = 168.0;
const RATE_COLS_GAP: f32 = 32.0;

fn traffic_history_hash(down: &VecDeque<u64>, up: &VecDeque<u64>, sample_n: usize) -> u64 {
    // 64-bit FNV-1a over the visible window tail with zero allocations.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(sample_n as u64);
    mix(down.len().min(sample_n) as u64);
    for &v in down.iter().rev().take(sample_n) {
        mix(v);
    }
    mix(up.len().min(sample_n) as u64);
    for &v in up.iter().rev().take(sample_n) {
        mix(v);
    }
    h
}

pub fn view(s: &UiState, p: Palette) -> El {
    let (down_num, down_unit) = format_rate(s.app.current_down_bps);
    let (up_num, up_unit) = format_rate(s.app.current_up_bps);

    let sample_n = s.app.traffic_window.sample_count();
    let history_hash = traffic_history_hash(&s.app.down_history, &s.app.up_history, sample_n);
    let chart_version = (
        s.app.traffic_window,
        s.app.settings.color_theme,
        p.dark,
        history_hash,
    );
    let chart_el = memo("ov-traffic-chart", chart_version, || {
        let down_slice: Vec<u64> = s
            .app
            .down_history
            .iter()
            .rev()
            .take(sample_n)
            .copied()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let up_slice: Vec<u64> = s
            .app
            .up_history
            .iter()
            .rev()
            .take(sample_n)
            .copied()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        el().key("ov-traffic-chart")
            .w_full()
            .pl(12.0)
            .pr(8.0)
            .pt(8.0)
            .child(traffic_chart(&down_slice, &up_slice, p))
    });

    let (dl_val, dl_unit) = format_bytes_parts(s.app.session_down_bytes);
    let (ul_val, ul_unit) = format_bytes_parts(s.app.session_up_bytes);
    let (tcp_count, udp_count) = s.app.tcp_udp_counts();

    let window_seg = seg_container(
        "overview:window-seg",
        p,
        vec![
            seg_item(
                "win-60s",
                "60 秒",
                s.app.traffic_window == TrafficWindow::Seconds60,
                p,
                |st| st.app.traffic_window = TrafficWindow::Seconds60,
            ),
            seg_item(
                "win-5m",
                "5 分钟",
                s.app.traffic_window == TrafficWindow::Minutes5,
                p,
                |st| st.app.traffic_window = TrafficWindow::Minutes5,
            ),
        ],
    );

    let dl_legend_dash = if p.multi_pastel {
        el().size(12.0, 2.5).radius(1.25).linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [
                (0.0, p.chart_stops[0]),
                (0.5, p.chart_stops[1]),
                (1.0, p.chart_stops[2]),
            ],
        )
    } else {
        el().size(8.0, 2.0).radius(1.0).fill(p.accent)
    };
    let legend = row()
        .items_center()
        .gap(14.0)
        .child(
            row()
                .items_center()
                .gap(6.0)
                .child(dl_legend_dash)
                .child(text("下载").font(sans(11.0, 400.0)).color(p.ink3)),
        )
        .child(
            row()
                .items_center()
                .gap(6.0)
                .child(el().size(8.0, 2.0).radius(1.0).fill(p.up))
                .child(text("上传").font(sans(11.0, 400.0)).color(p.ink3)),
        );

    let left_traffic = col()
        .grow(1.0)
        .min_w(0.0)
        .pb(10.0)
        .child(
            row()
                .w_full()
                .px(20.0)
                .pt(16.0)
                .items_center()
                .justify_between()
                .child(text("实时流量").font(sans(12.0, 500.0)).color(p.ink2))
                .child(
                    row()
                        .items_center()
                        .gap(12.0)
                        .child(legend)
                        .child(window_seg),
                ),
        )
        .child(
            row()
                .key("ov-rate-row")
                .px(20.0)
                .pt(18.0)
                .pb(4.0)
                .gap(RATE_COLS_GAP)
                .instant_changes()
                .motion_intent(MotionIntent::STEP)
                .child(
                    col()
                        .key("ov-down-col")
                        .min_w(RATE_DOWN_COL_MIN_W)
                        .gap(6.0)
                        .child(
                            row()
                                .items_center()
                                .gap(5.0)
                                .child(icon(&icons::ARROW_DOWN, 13.0).color(p.accent))
                                .child(text("下载").font(sans(12.0, 400.0)).color(p.accent)),
                        )
                        .child(
                            row()
                                .key("ov-down-rate")
                                .items_end()
                                .gap(6.0)
                                .child(
                                    text(down_num)
                                        .key("ov-down-num")
                                        .font(mono(40.0, 500.0).lh(42.0))
                                        .color(p.ink),
                                )
                                .child(
                                    text(down_unit)
                                        .key("ov-down-unit")
                                        .font(sans(13.0, 400.0))
                                        .color(p.ink2)
                                        .pb(4.0),
                                ),
                        ),
                )
                .child(
                    col()
                        .key("ov-up-col")
                        .gap(6.0)
                        .child(
                            row()
                                .items_center()
                                .gap(5.0)
                                .child(icon(&icons::ARROW_UP, 13.0).color(p.ink3))
                                .child(text("上传").font(sans(12.0, 400.0)).color(p.ink3)),
                        )
                        .child(
                            row()
                                .key("ov-up-rate")
                                .items_end()
                                .gap(6.0)
                                .child(
                                    text(up_num)
                                        .key("ov-up-num")
                                        .font(mono(40.0, 500.0).lh(42.0))
                                        .color(p.up_ink),
                                )
                                .child(
                                    text(up_unit)
                                        .key("ov-up-unit")
                                        .font(sans(13.0, 400.0))
                                        .color(p.ink2)
                                        .pb(4.0),
                                ),
                        ),
                ),
        )
        .child(chart_el);

    let stat_cell = |label: &str, val: String, unit: &str, meta: Option<String>| {
        let mut val_row = row()
            .w_full()
            .items_end()
            .gap(5.0)
            .instant_changes()
            .motion_intent(MotionIntent::STEP)
            .child(text(val).font(mono(20.0, 500.0)).color(p.ink))
            .child(text(unit).font(sans(12.0, 400.0)).color(p.ink2).pb(2.0));
        if let Some(m) = meta {
            val_row = val_row.child(
                el().grow(1.0).child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(text(m).font(sans(11.0, 400.0)).color(p.ink3).pb(2.0)),
                ),
            );
        }
        col()
            .grow(1.0)
            .w_full()
            .px(20.0)
            .justify_center()
            .gap(4.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
            .child(text(label).font(sans(11.0, 400.0)).color(p.ink3))
            .child(val_row)
    };

    let right_stats = col()
        .w(292.0)
        .my(14.0)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.line)
        .child(stat_cell("本次下载", dl_val, dl_unit, None))
        .child(stat_cell("本次上传", ul_val, ul_unit, None))
        .child(stat_cell(
            "活跃连接",
            s.app.connections.connections.len().to_string(),
            "条",
            Some(format!("TCP {tcp_count} · UDP {udp_count}")),
        ))
        .child(memory_stat_cell(s, p));

    let traffic_card = card(p)
        .key("ov-traffic-card")
        .w_full()
        .child(
            row()
                .w_full()
                .items_stretch()
                .child(left_traffic)
                .child(right_stats),
        )
        .into_el();

    let bottom_row = row()
        .w_full()
        .gap(16.0)
        .items_stretch()
        .child(exit_card(s, p))
        .child(rule_hits_card(s, p))
        .child(top_hosts_card(s, p));

    col()
        .w_full()
        .gap(16.0)
        .child(traffic_card)
        .child(bottom_row)
}

fn memory_stat_cell(s: &UiState, p: Palette) -> El {
    let (mem_val, mem_unit) = if s.app.has_memory_sample() {
        format_bytes_parts(s.app.total_memory_bytes())
    } else {
        ("—".into(), "")
    };
    let peak_label = if s.app.memory_peak_bytes > 0 {
        format!("峰值 {}", format_bytes(s.app.memory_peak_bytes))
    } else {
        "峰值 —".into()
    };
    let client_str = s
        .app
        .client_memory_bytes
        .map(format_bytes)
        .unwrap_or_else(|| "—".into());
    let core_str = s
        .app
        .core_memory_bytes
        .map(format_bytes)
        .unwrap_or_else(|| "—".into());

    let mut total_part = row()
        .key("ov-mem-total")
        .items_end()
        .gap(5.0)
        .child(text(mem_val).font(mono(20.0, 500.0)).color(p.ink));
    if !mem_unit.is_empty() {
        total_part = total_part.child(text(mem_unit).font(sans(12.0, 400.0)).color(p.ink2).pb(2.0));
    }

    let val_row = row().w_full().items_end().gap(8.0).child(total_part).child(
        el().grow(1.0).min_w(0.0).child(
            row().w_full().min_w(0.0).justify_end().child(
                text(peak_label)
                    .key("ov-mem-peak")
                    .font(sans(11.0, 400.0))
                    .color(p.ink3)
                    .pb(2.0)
                    .min_w(0.0)
                    .truncate(),
            ),
        ),
    );

    let breakdown_row = row()
        .key("ov-mem-breakdown")
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            row()
                .key("ov-mem-client")
                .items_center()
                .gap(4.0)
                .child(text("界面").font(sans(11.0, 400.0)).color(p.ink3))
                .child(text(client_str).font(mono(11.0, 400.0)).color(p.ink2)),
        )
        .child(text("·").font(sans(11.0, 400.0)).color(p.ink3))
        .child(
            row()
                .key("ov-mem-core")
                .items_center()
                .gap(4.0)
                .child(text("内核").font(sans(11.0, 400.0)).color(p.ink3))
                .child(text(core_str).font(mono(11.0, 400.0)).color(p.ink2)),
        );

    col()
        .key("ov-mem-cell")
        .grow(1.0)
        .w_full()
        .px(20.0)
        .pt(6.0)
        .pb(2.0)
        .justify_center()
        .gap(3.0)
        .child(text("内存占用").font(sans(11.0, 400.0)).color(p.ink3))
        .child(val_row)
        .child(breakdown_row)
}

fn exit_card(s: &UiState, p: Palette) -> El {
    let exit = s.app.resolved_exit();
    let delay_pill = exit.delay_ms.map(|ms| {
        let (fg, bg) = if ms < 100 {
            (p.good_ink, p.good_soft)
        } else if ms < 180 {
            (p.warn_ink, p.warn_soft)
        } else {
            (p.bad_ink, p.bad_soft)
        };
        pill(format!("{ms} ms"), fg, bg, true)
    });

    let mut top = row()
        .w_full()
        .items_center()
        .gap(12.0)
        .child(country_badge_box(&exit.badge, true, true, p))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(&exit.name)
                        .font(sans(20.0, 600.0))
                        .color(p.ink)
                        .truncate(),
                )
                .child(
                    text(&exit.subtitle)
                        .font(sans(12.0, 400.0))
                        .color(p.ink3)
                        .truncate(),
                ),
        );
    if let Some(dp) = delay_pill {
        top = top.child(dp);
    }

    let mut hops_row = row().w_full().flex_wrap().items_center().gap(6.0);
    let last_idx = exit.route_hops.len().saturating_sub(1);
    for (idx, hop) in exit.route_hops.iter().enumerate() {
        let is_end = idx == last_idx;
        let hop_el = el()
            .h(24.0)
            .px(8.0)
            .radius(6.0)
            .fill(if is_end { p.accent_soft } else { p.tag_bg })
            .border(1.0, if is_end { p.accent_line } else { p.line })
            .center()
            .child(
                text(hop)
                    .font(sans(12.0, if is_end { 500.0 } else { 400.0 }))
                    .color(if is_end { p.accent_text } else { p.ink2 }),
            );
        hops_row = hops_row.child(hop_el);
        if !is_end {
            hops_row = hops_row.child(text("→").font(sans(11.0, 400.0)).color(p.ink3));
        }
    }

    let foot = row()
        .key("ov-exit-foot")
        .w_full()
        .pt(14.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.line)
        .gap(12.0)
        .child(
            col()
                .key("ov-exit-ip")
                .grow(1.0)
                .gap(4.0)
                .child(text("出口 IP").font(sans(11.0, 400.0)).color(p.ink3))
                .child(
                    text(exit.exit_ip.as_deref().unwrap_or("—"))
                        .font(mono(13.0, 400.0))
                        .color(p.ink)
                        .truncate(),
                ),
        )
        .child(
            col()
                .key("ov-exit-location")
                .grow(1.0)
                .gap(4.0)
                .child(text("所在地").font(sans(11.0, 400.0)).color(p.ink3))
                .child(
                    text(exit.location.as_deref().unwrap_or("—"))
                        .font(sans(13.0, 400.0))
                        .color(p.ink)
                        .truncate(),
                ),
        )
        .child(
            col()
                .key("ov-exit-stability")
                .w(68.0)
                .gap(4.0)
                .child(text("稳定性").font(sans(11.0, 400.0)).color(p.ink3))
                .child(
                    text(exit.stability.as_deref().unwrap_or("—"))
                        .font(mono(13.0, 400.0))
                        .color(p.ink),
                ),
        );

    card(p)
        .key("ov-exit-card")
        .grow(1.25)
        .min_w(0.0)
        .padding(20.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(text("当前出口").font(sans(12.0, 500.0)).color(p.ink2))
                .child(
                    if s.app.settings.subscriptions.is_empty()
                        && s.app.proxies.leaf_node_count() == 0
                    {
                        button_ghost("ov-add-sub", None, "添加订阅", true, false, p, |st| {
                            st.app.add_sub_open = true;
                            st.go(Page::Settings);
                        })
                    } else {
                        button_ghost("ov-switch-exit", None, "切换", false, false, p, |st| {
                            st.go(Page::Proxies)
                        })
                    },
                ),
        )
        .child(top)
        .child(hops_row)
        .child(foot)
        .into_el()
}

fn rule_hits_card(s: &UiState, p: Palette) -> El {
    let hits = s.app.top_rule_hits();
    let rows: Vec<El> = if hits.is_empty() {
        vec![
            el().py(24.0).center().child(
                text("暂无规则命中记录")
                    .font(sans(12.0, 400.0))
                    .color(p.ink3),
            ),
        ]
    } else {
        hits.into_iter()
            .enumerate()
            .map(|(idx, h)| {
                let bar_color = p.rule_hit_bar_color(&h.policy, h.muted, idx);
                col()
                    .w_full()
                    .gap(6.0)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .child(
                                text(&h.rule_text)
                                    .font(sans(12.0, 400.0))
                                    .color(p.ink)
                                    .truncate()
                                    .min_w(0.0),
                            )
                            .child(
                                text(format!("→ {}", h.policy))
                                    .font(sans(11.0, 400.0))
                                    .color(p.ink3),
                            )
                            .child(
                                el().grow(1.0).child(
                                    row().w_full().justify_end().child(
                                        text(format!("{}%", h.pct))
                                            .font(mono(11.0, 400.0))
                                            .color(p.ink2),
                                    ),
                                ),
                            ),
                    )
                    .child(progress_bar_fluid_colored(
                        h.pct as f32 / 100.0,
                        bar_color,
                        p,
                    ))
            })
            .collect()
    };

    card(p)
        .key("ov-rule-hits-card")
        .grow(1.0)
        .min_w(0.0)
        .padding(20.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(text("规则命中").font(sans(12.0, 500.0)).color(p.ink2))
                .child(text("本次会话").font(sans(11.0, 400.0)).color(p.ink3)),
        )
        .child(col().w_full().gap(12.0).children(rows))
        .into_el()
}

fn top_hosts_card(s: &UiState, p: Palette) -> El {
    let hosts = s.app.top_hosts();
    let rows: Vec<El> = if hosts.is_empty() {
        vec![
            el().py(24.0).center().child(
                text("暂无活跃目标流量")
                    .font(sans(12.0, 400.0))
                    .color(p.ink3),
            ),
        ]
    } else {
        hosts
            .into_iter()
            .map(|h| {
                row()
                    .w_full()
                    .items_center()
                    .gap(10.0)
                    .child(app_avatar(&h.badge_char, &h.app, 22.0, p))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(
                                text(&h.host)
                                    .font(sans(12.0, 500.0))
                                    .color(p.ink)
                                    .truncate(),
                            )
                            .child(
                                text(&h.app)
                                    .font(sans(11.0, 400.0))
                                    .color(p.ink3)
                                    .truncate(),
                            ),
                    )
                    .child(
                        text(format_bytes(h.total_bytes))
                            .font(mono(12.0, 400.0))
                            .color(p.ink2),
                    )
            })
            .collect()
    };

    card(p)
        .key("ov-top-hosts-card")
        .grow(1.0)
        .min_w(0.0)
        .padding(20.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(text("流量最多的目标").font(sans(12.0, 500.0)).color(p.ink2))
                .child(text("本次会话").font(sans(11.0, 400.0)).color(p.ink3)),
        )
        .child(col().w_full().gap(12.0).children(rows))
        .into_el()
}
