//! Smooth cubic-bezier real-time traffic curves built on Rune's native vector `Shape`.

#[cfg(test)]
use std::cell::Cell;

use meowoo_model::format::format_rate;
use rune::{Color, El, LineCap, Shape, canvas, col, el, row, text};

use crate::theme::{Palette, mono, sample_tri_gradient};

/// Target polyline density across the 640pt Overview chart width for smooth stroke curves.
/// At 60 samples (10.8pt spacing) this subdivides each cubic segment 3× (178 pts, ~3.6pt spacing);
/// at 300 samples (2.14pt spacing) raw points are already denser than 3pt so no extra subdivision
/// is emitted.
const OVERVIEW_STROKE_TARGET_PTS: usize = 180;

/// Maximum vertex count for translucent area-fill envelopes on the 640pt Overview chart.
/// Keeps Rune's per-frame ear-clipping triangulation bounded even under maximally noisy 300-point
/// 5-minute traffic histories while staying hidden beneath the 1.8pt stroke.
const OVERVIEW_FILL_MAX_PTS: usize = 96;

/// Base Ramer-Douglas-Peucker simplification tolerance (in viewBox points) for area-fill envelopes.
const OVERVIEW_FILL_RDP_EPSILON: f32 = 0.75;

/// Number of contiguous horizontal color buckets for `multi_pastel` 3-stop stroke sweeps.
/// 32 buckets across 640pt (20pt/bucket) keeps color steps below 8-bit banding while avoiding
/// per-segment `Op::Stroke` explosion.
const TRI_STROKE_BUCKETS: usize = 32;

/// Number of horizontal columns and vertical fade slices for `multi_pastel` area fills.
const OVERVIEW_MULTI_COLS: usize = 20;
const OVERVIEW_MULTI_V_SLICES: usize = 10;

/// Number of vertical fade slices for single-color Catppuccin area fills.
const OVERVIEW_SINGLE_V_SLICES: usize = 12;

/// Minimum vertical height (in viewBox points) required before emitting a fade-band fill polygon.
const MIN_BAND_HEIGHT: f32 = 0.25;

#[cfg(test)]
thread_local! {
    static TRAFFIC_CHART_BUILDS: Cell<usize> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn reset_traffic_chart_build_count() {
    TRAFFIC_CHART_BUILDS.with(|c| c.set(0));
}

#[cfg(test)]
pub(crate) fn traffic_chart_build_count() -> usize {
    TRAFFIC_CHART_BUILDS.with(Cell::get)
}

/// Full 176pt Overview real-time traffic chart (download curve + translucent area + upload curve + grid + axis labels).
pub fn traffic_chart(down: &[u64], up: &[u64], p: Palette) -> El {
    #[cfg(test)]
    TRAFFIC_CHART_BUILDS.with(|c| c.set(c.get() + 1));

    let (shape, nice_step) = build_traffic_chart_shape(down, up, p);

    let axis_labels: Vec<El> = (0..=3)
        .rev()
        .map(|k| {
            let label = if k == 0 {
                "0".into()
            } else {
                let (v, u) = format_rate((nice_step * k as f64) as u64);
                let short_u = match u {
                    "MB/s" => "M",
                    "KB/s" => "K",
                    _ => "B",
                };
                format!("{v}{short_u}")
            };
            text(label).font(mono(10.0, 400.0)).color(p.ink3)
        })
        .collect();

    row()
        .w_full()
        .h(176.0)
        .gap(8.0)
        .items_stretch()
        .instant_changes()
        .child(canvas(shape).grow(1.0).h_full().min_w(0.0))
        .child(
            col()
                .w(42.0)
                .h_full()
                .py(6.0)
                .justify_between()
                .items_end()
                .children(axis_labels),
        )
}

fn build_traffic_chart_shape(down: &[u64], up: &[u64], p: Palette) -> (Shape, f64) {
    let n = down.len().max(2);
    let max_val = down
        .iter()
        .chain(up.iter())
        .copied()
        .max()
        .unwrap_or(0)
        .max(1024);

    // Nice 3-step axis ceiling matching `index.html`
    let raw_step = (max_val as f64 * 1.15) / 3.0;
    let mag = 10f64.powf(raw_step.log10().floor());
    let nice_step = (raw_step / mag).ceil() * mag;
    let top = (nice_step * 3.0).max(3.0);

    let vb_w = 640.0_f32;
    let vb_h = 176.0_f32;
    let pad_top = 12.0_f32;
    let pad_bot = 8.0_f32;
    let plot_h = vb_h - pad_top - pad_bot;

    let px = |i: usize| -> f32 { (i as f32 / (n - 1) as f32) * vb_w };
    let py = |v: u64| -> f32 {
        let ratio = (v as f64 / top).clamp(0.0, 1.0) as f32;
        vb_h - pad_bot - ratio * plot_h
    };

    let down_pts: Vec<[f32; 2]> = (0..n)
        .map(|i| [px(i), py(*down.get(i).unwrap_or(&0))])
        .collect();
    let up_pts: Vec<[f32; 2]> = (0..n)
        .map(|i| [px(i), py(*up.get(i).unwrap_or(&0))])
        .collect();

    let mut shape = Shape::new().view_box(vb_w, vb_h);

    // Horizontal reference lines (0, 1/3, 2/3, 3/3)
    for k in 0..=3 {
        let y = py((nice_step * k as f64) as u64);
        let c = if k == 0 { p.line2 } else { p.line };
        shape = shape.line([0.0, y], [vb_w, y], 1.0, LineCap::Butt, c);
    }

    let steps = adaptive_steps_per_seg(n, OVERVIEW_STROKE_TARGET_PTS);
    let curve_down = sample_smooth_pts(&down_pts, steps);
    let curve_up = sample_smooth_pts(&up_pts, steps);
    let fill_down = simplify_fill_curve(
        &curve_down,
        OVERVIEW_FILL_RDP_EPSILON,
        OVERVIEW_FILL_MAX_PTS,
    );

    let baseline = vb_h - pad_bot;
    let y_min = fill_down.iter().map(|pt| pt[1]).fold(baseline, f32::min);

    if p.multi_pastel {
        // Multi-pastel themes: 3-stop horizontal gradient + smooth vertical fade under download curve.
        // Scale per-slice alpha by 14/10 so peak cumulative opacity matches the original 14-slice look.
        shape = fill_tri_gradient_area(
            shape,
            &fill_down,
            vb_w,
            y_min,
            baseline,
            p.chart_stops,
            OVERVIEW_MULTI_COLS,
            OVERVIEW_MULTI_V_SLICES,
            if p.dark { 0.028 } else { 0.0308 },
        );

        // Subtle translucent mint/sage wash under upload curve.
        let fill_up =
            simplify_fill_curve(&curve_up, OVERVIEW_FILL_RDP_EPSILON, OVERVIEW_FILL_MAX_PTS);
        shape = push_fade_band_fills(
            shape,
            &fill_up,
            baseline,
            p.up.alpha(if p.dark { 0.07 } else { 0.08 }),
        );

        // Upload curve (mint teal / sea-salt mint / sage green).
        shape = shape.stroke_with(curve_up, false, 1.35, LineCap::Round, p.up.alpha(0.92));

        // Bucketed 3-stop horizontal gradient download curve.
        shape = stroke_tri_gradient_curve(
            shape,
            &curve_down,
            vb_w,
            1.9,
            p.chart_stops,
            TRI_STROKE_BUCKETS,
        );
    } else {
        // Default Catppuccin: single-color Mauve vertical fade + curve.
        // Scale per-slice alpha by 16/12 so peak cumulative opacity stays identical.
        let slice_alpha = if p.dark { 0.012 } else { 0.020 };
        let fill_color = p.accent_fill.alpha(slice_alpha);
        for s in 1..=OVERVIEW_SINGLE_V_SLICES {
            let t = s as f32 / OVERVIEW_SINGLE_V_SLICES as f32;
            let y_cut = y_min + t * (baseline - y_min);
            shape = push_fade_band_fills(shape, &fill_down, y_cut, fill_color);
        }

        shape = shape.stroke_with(curve_up, false, 1.3, LineCap::Round, p.up.alpha(0.9));
        shape = shape.stroke_with(curve_down, false, 1.8, LineCap::Round, p.accent_fill);
    }

    // Active endpoint marker + vertical hairline
    if let Some(&last) = down_pts.last() {
        let (dot_core, dot_halo, hairline) = if p.multi_pastel {
            let end_c = p.chart_stops[2];
            (end_c, end_c.alpha(0.24), end_c.alpha(0.35))
        } else {
            (p.accent_2, p.accent.alpha(0.18), p.accent.alpha(0.35))
        };
        shape = shape.line(
            [last[0], last[1]],
            [last[0], vb_h - pad_bot],
            1.0,
            LineCap::Butt,
            hairline,
        );
        shape = shape
            .fill(circle_poly(last, 6.5, 16), dot_halo)
            .fill(circle_poly(last, 3.2, 16), dot_core);
    }

    (shape, nice_step)
}

/// Compact 34pt sparkline used in the menubar flyout hero card.
pub fn mini_sparkline(down: &[u64], up: &[u64], p: Palette) -> El {
    let take_n = 40;
    let d_slice = if down.len() > take_n {
        &down[down.len() - take_n..]
    } else {
        down
    };
    let u_slice = if up.len() > take_n {
        &up[up.len() - take_n..]
    } else {
        up
    };
    let n = d_slice.len().max(2);
    let max_val = d_slice
        .iter()
        .chain(u_slice.iter())
        .copied()
        .max()
        .unwrap_or(0)
        .max(1024);
    let top = max_val as f64 * 1.15;

    let vb_w = 284.0_f32;
    let vb_h = 34.0_f32;
    let px = |i: usize| (i as f32 / (n - 1) as f32) * vb_w;
    let py = |v: u64| vb_h - 2.0 - ((v as f64 / top).clamp(0.0, 1.0) as f32) * (vb_h - 6.0);

    let d_pts: Vec<[f32; 2]> = (0..n)
        .map(|i| [px(i), py(*d_slice.get(i).unwrap_or(&0))])
        .collect();
    let u_pts: Vec<[f32; 2]> = (0..n)
        .map(|i| [px(i), py(*u_slice.get(i).unwrap_or(&0))])
        .collect();

    let steps = adaptive_steps_per_seg(n, 100);
    let dense_d = sample_smooth_pts(&d_pts, steps);
    let dense_u = sample_smooth_pts(&u_pts, steps);
    let fill_d = simplify_fill_curve(&dense_d, 0.5, 64);
    let baseline = vb_h - 1.0;
    let y_min = fill_d.iter().map(|pt| pt[1]).fold(baseline, f32::min);
    let mut shape = Shape::new().view_box(vb_w, vb_h);

    if p.multi_pastel {
        shape = fill_tri_gradient_area(
            shape,
            &fill_d,
            vb_w,
            y_min,
            baseline,
            p.chart_stops,
            16,
            6,
            if p.dark { 0.042 } else { 0.048 },
        );
        shape = shape.stroke_with(dense_u, false, 1.15, LineCap::Round, p.up.alpha(0.88));
        shape = stroke_tri_gradient_curve(shape, &dense_d, vb_w, 1.6, p.chart_stops, 20);
    } else {
        let slices = 6usize;
        let slice_alpha = if p.dark { 0.020 } else { 0.035 };
        let fill_color = p.accent_fill.alpha(slice_alpha);
        for s in 1..=slices {
            let t = s as f32 / slices as f32;
            let y_cut = y_min + t * (baseline - y_min);
            shape = push_fade_band_fills(shape, &fill_d, y_cut, fill_color);
        }
        shape = shape
            .stroke_with(dense_u, false, 1.1, LineCap::Round, p.up.alpha(0.8))
            .stroke_with(dense_d, false, 1.5, LineCap::Round, p.accent_fill);
    }

    el().w_full().h(34.0).child(canvas(shape).w_full().h_full())
}

/// Computes cubic subdivision steps per input segment to stay near `target_pts` without
/// oversampling already-dense series (such as 300-point 5-minute histories).
fn adaptive_steps_per_seg(point_count: usize, target_pts: usize) -> usize {
    let segs = point_count.saturating_sub(1);
    if segs == 0 {
        return 1;
    }
    (target_pts / segs).clamp(1, 4)
}

/// Fills a 2D gradient area under `fill_pts`: 3-stop horizontal pastel sweep combined with a
/// smooth top-to-bottom vertical alpha fade down to `baseline`.
///
/// Slices `fill_pts` at uniform horizontal column boundaries (`x_left..x_right`) so RDP-simplified
/// curves keep a uniform color sweep and adjacent columns share exact boundary vertices.
#[allow(clippy::too_many_arguments)]
fn fill_tri_gradient_area(
    mut shape: Shape,
    fill_pts: &[[f32; 2]],
    vb_w: f32,
    y_min: f32,
    baseline: f32,
    stops: [Color; 3],
    columns: usize,
    v_slices: usize,
    slice_alpha: f32,
) -> Shape {
    if fill_pts.len() < 2 || columns == 0 || v_slices == 0 || vb_w <= 0.0 {
        return shape;
    }
    let mut col_pts = Vec::with_capacity(16);
    for c in 0..columns {
        let x0 = (c as f32 / columns as f32) * vb_w;
        let x1 = ((c + 1) as f32 / columns as f32) * vb_w;
        slice_polyline_x(fill_pts, x0, x1, &mut col_pts);
        if col_pts.len() < 2 {
            continue;
        }
        let col_y_min = col_pts.iter().map(|pt| pt[1]).fold(baseline, f32::min);
        if col_y_min >= baseline - MIN_BAND_HEIGHT {
            continue;
        }
        let t = ((x0 + x1) * 0.5 / vb_w).clamp(0.0, 1.0);
        let col_color = sample_tri_gradient(stops, t).alpha(slice_alpha);
        for s in 1..=v_slices {
            let v_t = s as f32 / v_slices as f32;
            let y_cut = y_min + v_t * (baseline - y_min);
            if col_y_min >= y_cut - MIN_BAND_HEIGHT {
                continue;
            }
            shape = push_fade_band_fills(shape, &col_pts, y_cut, col_color);
        }
    }
    shape
}

/// Strokes a polyline with a smooth 3-stop horizontal color sweep using contiguous multi-point
/// buckets instead of emitting one `Op::Stroke` per segment.
fn stroke_tri_gradient_curve(
    mut shape: Shape,
    pts: &[[f32; 2]],
    vb_w: f32,
    width: f32,
    stops: [Color; 3],
    buckets: usize,
) -> Shape {
    let total_segs = pts.len().saturating_sub(1);
    if total_segs == 0 || buckets == 0 {
        return shape;
    }
    let inv_w = 1.0 / vb_w.max(1.0);
    let count = buckets.min(total_segs);
    for b in 0..count {
        let start = (b * total_segs) / count;
        let end = ((b + 1) * total_segs) / count;
        if end <= start {
            continue;
        }
        let sub = &pts[start..=end];
        let mid_x = (sub[0][0] + sub[sub.len() - 1][0]) * 0.5;
        let t = (mid_x * inv_w).clamp(0.0, 1.0);
        let c = sample_tri_gradient(stops, t);
        shape = shape.stroke_with(sub.to_vec(), false, width, LineCap::Round, c);
    }
    shape
}

/// Samples a Catmull-Rom-style cubic spline through `pts`.
/// When `steps_per_seg <= 1`, returns `pts` directly with zero extra subdivision.
fn sample_smooth_pts(pts: &[[f32; 2]], steps_per_seg: usize) -> Vec<[f32; 2]> {
    if pts.len() < 2 || steps_per_seg <= 1 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity((pts.len() - 1) * steps_per_seg + 1);
    let tension = 0.18_f32;
    for i in 0..pts.len() - 1 {
        let p0 = if i == 0 { pts[0] } else { pts[i - 1] };
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = if i + 2 < pts.len() {
            pts[i + 2]
        } else {
            pts[i + 1]
        };
        let c1 = [
            p1[0] + (p2[0] - p0[0]) * tension,
            p1[1] + (p2[1] - p0[1]) * tension,
        ];
        let c2 = [
            p2[0] - (p3[0] - p1[0]) * tension,
            p2[1] - (p3[1] - p1[1]) * tension,
        ];
        for s in 0..steps_per_seg {
            let t = s as f32 / steps_per_seg as f32;
            let u = 1.0 - t;
            let x = u * u * u * p1[0]
                + 3.0 * u * u * t * c1[0]
                + 3.0 * u * t * t * c2[0]
                + t * t * t * p2[0];
            let y = u * u * u * p1[1]
                + 3.0 * u * u * t * c1[1]
                + 3.0 * u * t * t * c2[1]
                + t * t * t * p2[1];
            out.push([x, y]);
        }
    }
    if let Some(&last) = pts.last() {
        out.push(last);
    }
    out
}

/// Simplifies an x-monotone curve for translucent area fills using peak-preserving
/// Ramer-Douglas-Peucker simplification while capping the final vertex count to `max_pts`.
fn simplify_fill_curve(pts: &[[f32; 2]], base_epsilon: f32, max_pts: usize) -> Vec<[f32; 2]> {
    if pts.len() <= 3 || max_pts < 3 {
        return pts.to_vec();
    }
    let mut eps = base_epsilon.max(0.1);
    let mut simplified = rdp_simplify(pts, eps);
    while simplified.len() > max_pts && eps < 32.0 {
        eps *= 1.5;
        simplified = rdp_simplify(pts, eps);
    }
    if simplified.len() <= max_pts {
        return simplified;
    }
    // Worst-case fallback for extreme high-frequency oscillation: uniform stride keeping endpoints.
    let mut out = Vec::with_capacity(max_pts);
    let last_idx = simplified.len() - 1;
    for i in 0..max_pts {
        let idx = (i * last_idx) / (max_pts - 1);
        out.push(simplified[idx]);
    }
    out
}

fn rdp_simplify(pts: &[[f32; 2]], epsilon: f32) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n <= 2 {
        return pts.to_vec();
    }
    let eps_sq = epsilon * epsilon;
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;

    let mut stack = vec![(0usize, n - 1)];
    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let a = pts[start];
        let b = pts[end];
        let mut best_idx = start;
        let mut best_dist_sq = 0.0_f32;
        for (i, &p) in pts.iter().enumerate().take(end).skip(start + 1) {
            let d_sq = point_segment_dist_sq(p, a, b);
            if d_sq > best_dist_sq {
                best_dist_sq = d_sq;
                best_idx = i;
            }
        }
        if best_dist_sq > eps_sq {
            keep[best_idx] = true;
            stack.push((start, best_idx));
            stack.push((best_idx, end));
        }
    }

    pts.iter()
        .enumerate()
        .filter_map(|(i, &pt)| keep[i].then_some(pt))
        .collect()
}

fn point_segment_dist_sq(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        let ex = p[0] - a[0];
        let ey = p[1] - a[1];
        return ex * ex + ey * ey;
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a[0] + t * dx;
    let proj_y = a[1] + t * dy;
    let ex = p[0] - proj_x;
    let ey = p[1] - proj_y;
    ex * ex + ey * ey
}

/// Extracts the sub-polyline of an x-monotone curve clipped to `[x0, x1]`, linearly interpolating
/// exact boundary points at `x0` and `x1`.
fn slice_polyline_x(pts: &[[f32; 2]], x0: f32, x1: f32, out: &mut Vec<[f32; 2]>) {
    out.clear();
    if pts.len() < 2 || x1 <= x0 {
        return;
    }
    let y_start = eval_y_at_x(pts, x0);
    out.push([x0, y_start]);
    for &pt in pts {
        if pt[0] > x0 + 1e-3 && pt[0] < x1 - 1e-3 {
            out.push(pt);
        }
    }
    let y_end = eval_y_at_x(pts, x1);
    out.push([x1, y_end]);
}

fn eval_y_at_x(pts: &[[f32; 2]], x: f32) -> f32 {
    if x <= pts[0][0] {
        return pts[0][1];
    }
    let last = pts[pts.len() - 1];
    if x >= last[0] {
        return last[1];
    }
    let idx = pts.partition_point(|pt| pt[0] < x);
    let a = pts[idx.saturating_sub(1)];
    let b = pts[idx];
    let dx = b[0] - a[0];
    if dx.abs() <= 1e-6 {
        return a[1];
    }
    let t = ((x - a[0]) / dx).clamp(0.0, 1.0);
    a[1] + (b[1] - a[1]) * t
}

/// Emits strictly simple, collinear-free polygons bounded above by `pts` (where `y < y_cut`) and
/// below by horizontal line `y_cut`.
///
/// Splitting at exact `y == y_cut` crossings skips zero-height regions and prevents collinear
/// boundary runs or self-touching pinch vertices from triggering Rune's worst-case ear-clipping
/// fallback.
fn push_fade_band_fills(mut shape: Shape, pts: &[[f32; 2]], y_cut: f32, color: Color) -> Shape {
    if pts.len() < 2 {
        return shape;
    }
    let mut poly: Vec<[f32; 2]> = Vec::new();
    let mut above_max_depth = 0.0_f32;

    let flush = |shape: Shape, poly: &mut Vec<[f32; 2]>, max_depth: &mut f32| -> Shape {
        let out = if poly.len() >= 3 && *max_depth >= MIN_BAND_HEIGHT {
            shape.fill(std::mem::take(poly), color)
        } else {
            poly.clear();
            shape
        };
        *max_depth = 0.0;
        out
    };

    let first = pts[0];
    let mut prev = first;
    let mut prev_above = first[1] < y_cut;
    if prev_above {
        poly.push([first[0], y_cut]);
        poly.push(first);
        above_max_depth = y_cut - first[1];
    }

    for &cur in &pts[1..] {
        let cur_above = cur[1] < y_cut;
        match (prev_above, cur_above) {
            (true, true) => {
                poly.push(cur);
                above_max_depth = above_max_depth.max(y_cut - cur[1]);
            }
            (true, false) => {
                let cross = intersect_y(prev, cur, y_cut);
                if poly.last().is_none_or(|&p| {
                    (p[0] - cross[0]).abs() > 1e-3 || (p[1] - cross[1]).abs() > 1e-3
                }) {
                    poly.push(cross);
                }
                shape = flush(shape, &mut poly, &mut above_max_depth);
            }
            (false, true) => {
                let cross = intersect_y(prev, cur, y_cut);
                poly.push(cross);
                poly.push(cur);
                above_max_depth = y_cut - cur[1];
            }
            (false, false) => {}
        }
        prev = cur;
        prev_above = cur_above;
    }

    if prev_above {
        poly.push([prev[0], y_cut]);
        shape = flush(shape, &mut poly, &mut above_max_depth);
    }

    shape
}

fn intersect_y(a: [f32; 2], b: [f32; 2], y_cut: f32) -> [f32; 2] {
    let dy = b[1] - a[1];
    if dy.abs() <= 1e-6 {
        return [b[0], y_cut];
    }
    let t = ((y_cut - a[1]) / dy).clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, y_cut]
}

fn circle_poly(center: [f32; 2], radius: f32, steps: usize) -> Vec<[f32; 2]> {
    (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_sampling_and_rdp_bound_300_point_geometry() {
        assert_eq!(adaptive_steps_per_seg(60, OVERVIEW_STROKE_TARGET_PTS), 3);
        assert_eq!(adaptive_steps_per_seg(300, OVERVIEW_STROKE_TARGET_PTS), 1);

        // Adversarial maximally noisy 300-point sawtooth wave must still stay <= OVERVIEW_FILL_MAX_PTS.
        let sawtooth: Vec<[f32; 2]> = (0..300)
            .map(|i| {
                let x = (i as f32 / 299.0) * 640.0;
                let y = if i % 2 == 0 { 20.0 } else { 150.0 };
                [x, y]
            })
            .collect();
        let simplified =
            simplify_fill_curve(&sawtooth, OVERVIEW_FILL_RDP_EPSILON, OVERVIEW_FILL_MAX_PTS);
        assert!(
            simplified.len() <= OVERVIEW_FILL_MAX_PTS,
            "fill curve len {} exceeded cap {}",
            simplified.len(),
            OVERVIEW_FILL_MAX_PTS
        );
        assert_eq!(simplified.first(), sawtooth.first());
        assert_eq!(simplified.last(), sawtooth.last());

        // Single-peak wave must preserve the exact peak vertex under RDP.
        let mut spike: Vec<[f32; 2]> = (0..300)
            .map(|i| [(i as f32 / 299.0) * 640.0, 140.0])
            .collect();
        spike[142][1] = 24.0;
        let simplified_spike =
            simplify_fill_curve(&spike, OVERVIEW_FILL_RDP_EPSILON, OVERVIEW_FILL_MAX_PTS);
        assert!(
            simplified_spike
                .iter()
                .any(|pt| (pt[1] - 24.0).abs() < 1e-3),
            "RDP fill simplification must preserve sharp traffic peaks"
        );
        assert!(
            simplified_spike.len() <= 10,
            "flat wave with one spike should collapse aggressively, got {} pts",
            simplified_spike.len()
        );
    }

    #[test]
    fn slice_polyline_x_and_fade_band_skip_empty_regions() {
        let pts = vec![[0.0, 100.0], [100.0, 20.0], [200.0, 100.0]];
        let mut sub = Vec::new();
        slice_polyline_x(&pts, 50.0, 150.0, &mut sub);
        assert_eq!(sub.len(), 3);
        assert!((sub[0][0] - 50.0).abs() < 1e-3 && (sub[0][1] - 60.0).abs() < 1e-3);
        assert!((sub[1][0] - 100.0).abs() < 1e-3 && (sub[1][1] - 20.0).abs() < 1e-3);
        assert!((sub[2][0] - 150.0).abs() < 1e-3 && (sub[2][1] - 60.0).abs() < 1e-3);

        // Cut above the entire curve (smaller y in screen coordinates) emits zero fills.
        let empty = push_fade_band_fills(Shape::new(), &pts, 10.0, Color::WHITE);
        assert!(
            empty.is_empty(),
            "band wholly above curve must emit no fill"
        );

        // Cut intersecting the peak emits a non-empty fill.
        let filled = push_fade_band_fills(Shape::new(), &pts, 60.0, Color::WHITE);
        assert!(!filled.is_empty());
    }
}
