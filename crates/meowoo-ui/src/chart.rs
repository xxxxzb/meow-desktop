//! Smooth cubic-bezier real-time traffic curves built on Rune's native vector `Shape` & `Path`.

use meowoo_model::format::format_rate;
use rune::{El, LineCap, Path, Shape, canvas, col, el, row, text};

use crate::theme::{Palette, mono, sample_tri_gradient};

/// Full 176pt Overview real-time traffic chart (download curve + translucent area + upload curve + grid + axis labels).
pub fn traffic_chart(down: &[u64], up: &[u64], p: Palette) -> El {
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

    let dense_down = sample_smooth_pts(&down_pts, 4);
    let baseline = vb_h - pad_bot;
    let y_min = dense_down.iter().map(|pt| pt[1]).fold(baseline, f32::min);

    if p.multi_pastel {
        // Multi-pastel themes: 3-stop horizontal gradient + smooth vertical fade under download curve.
        shape = fill_tri_gradient_area(
            shape,
            &dense_down,
            vb_w,
            y_min,
            baseline,
            p.chart_stops,
            28,
            14,
            if p.dark { 0.020 } else { 0.022 },
        );

        // Subtle translucent mint/sage wash under upload curve.
        let dense_up = sample_smooth_pts(&up_pts, 3);
        shape = shape.fill_path(
            &horizontal_fade_band(&dense_up, baseline),
            p.up.alpha(if p.dark { 0.07 } else { 0.08 }),
        );

        // Upload curve (mint teal / sea-salt mint / sage green).
        let curve_u = smooth_path(&up_pts);
        shape = shape.stroke_path(&curve_u, 1.35, LineCap::Round, p.up.alpha(0.92));

        // Segmented 3-stop horizontal gradient download curve.
        shape = stroke_tri_gradient_curve(shape, &dense_down, vb_w, 1.9, p.chart_stops);
    } else {
        // Default Catppuccin: single-color Mauve vertical fade + curve.
        let curve_d = smooth_path(&down_pts);
        let slices = 16usize;
        let slice_alpha = if p.dark { 0.009 } else { 0.015 };
        for s in 1..=slices {
            let t = s as f32 / slices as f32;
            let y_cut = y_min + t * (baseline - y_min);
            let band = horizontal_fade_band(&dense_down, y_cut);
            shape = shape.fill_path(&band, p.accent_fill.alpha(slice_alpha));
        }

        let curve_u = smooth_path(&up_pts);
        shape = shape.stroke_path(&curve_u, 1.3, LineCap::Round, p.up.alpha(0.9));
        shape = shape.stroke_path(&curve_d, 1.8, LineCap::Round, p.accent_fill);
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

    let dense_d = sample_smooth_pts(&d_pts, 3);
    let baseline = vb_h - 1.0;
    let y_min = dense_d.iter().map(|pt| pt[1]).fold(baseline, f32::min);
    let mut shape = Shape::new().view_box(vb_w, vb_h);

    if p.multi_pastel {
        shape = fill_tri_gradient_area(
            shape,
            &dense_d,
            vb_w,
            y_min,
            baseline,
            p.chart_stops,
            18,
            8,
            if p.dark { 0.032 } else { 0.036 },
        );
        shape = shape.stroke_path(&smooth_path(&u_pts), 1.15, LineCap::Round, p.up.alpha(0.88));
        shape = stroke_tri_gradient_curve(shape, &dense_d, vb_w, 1.6, p.chart_stops);
    } else {
        let slices = 8usize;
        let slice_alpha = if p.dark { 0.015 } else { 0.026 };
        for s in 1..=slices {
            let t = s as f32 / slices as f32;
            let y_cut = y_min + t * (baseline - y_min);
            shape = shape.fill_path(
                &horizontal_fade_band(&dense_d, y_cut),
                p.accent_fill.alpha(slice_alpha),
            );
        }
        shape = shape
            .stroke_path(&smooth_path(&u_pts), 1.1, LineCap::Round, p.up.alpha(0.8))
            .stroke_path(&smooth_path(&d_pts), 1.5, LineCap::Round, p.accent_fill);
    }

    el().w_full().h(34.0).child(canvas(shape).w_full().h_full())
}

/// Fills a 2D gradient area under `dense_pts`: 3-stop horizontal pastel sweep combined with a
/// smooth top-to-bottom vertical alpha fade down to `baseline`.
#[allow(clippy::too_many_arguments)]
fn fill_tri_gradient_area(
    mut shape: Shape,
    dense_pts: &[[f32; 2]],
    vb_w: f32,
    y_min: f32,
    baseline: f32,
    stops: [rune::Color; 3],
    columns: usize,
    v_slices: usize,
    slice_alpha: f32,
) -> Shape {
    let total_segs = dense_pts.len().saturating_sub(1);
    if total_segs == 0 || columns == 0 || v_slices == 0 {
        return shape;
    }
    let cols = columns.min(total_segs);
    for c in 0..cols {
        let start = (c * total_segs) / cols;
        let end = ((c + 1) * total_segs) / cols;
        if end <= start {
            continue;
        }
        let sub = &dense_pts[start..=end];
        let mid_x = (sub[0][0] + sub[sub.len() - 1][0]) * 0.5;
        let t = (mid_x / vb_w.max(1.0)).clamp(0.0, 1.0);
        let col_color = sample_tri_gradient(stops, t).alpha(slice_alpha);
        for s in 1..=v_slices {
            let v_t = s as f32 / v_slices as f32;
            let y_cut = y_min + v_t * (baseline - y_min);
            let band = horizontal_fade_band(sub, y_cut);
            shape = shape.fill_path(&band, col_color);
        }
    }
    shape
}

/// Strokes a densely sampled polyline with a smooth 3-stop horizontal color sweep.
fn stroke_tri_gradient_curve(
    mut shape: Shape,
    dense_pts: &[[f32; 2]],
    vb_w: f32,
    width: f32,
    stops: [rune::Color; 3],
) -> Shape {
    let inv_w = 1.0 / vb_w.max(1.0);
    for seg in dense_pts.windows(2) {
        let p0 = seg[0];
        let p1 = seg[1];
        let t = ((p0[0] + p1[0]) * 0.5 * inv_w).clamp(0.0, 1.0);
        let c = sample_tri_gradient(stops, t);
        shape = shape.line(p0, p1, width, LineCap::Round, c);
    }
    shape
}

fn smooth_path(pts: &[[f32; 2]]) -> Path {
    let mut path = Path::new();
    let Some(&first) = pts.first() else {
        return path;
    };
    path = path.move_to(first);
    let tension = 0.18_f32;
    for i in 0..pts.len().saturating_sub(1) {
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
        path = path.cubic_to(c1, c2, p2);
    }
    path
}

/// Samples the exact same cubic bezier spline as `smooth_path` into a dense polyline.
fn sample_smooth_pts(pts: &[[f32; 2]], steps_per_seg: usize) -> Vec<[f32; 2]> {
    if pts.len() < 2 {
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

/// Builds the polygon bounded above by `pts` and below by horizontal line `y_cut`.
/// Stacking evenly spaced cuts creates an artifact-free vertical linear gradient under any curve.
fn horizontal_fade_band(pts: &[[f32; 2]], y_cut: f32) -> Path {
    let Some(&first) = pts.first() else {
        return Path::new();
    };
    let Some(&last) = pts.last() else {
        return Path::new();
    };
    let clamped: Vec<[f32; 2]> = pts.iter().map(|&[x, y]| [x, y.min(y_cut)]).collect();
    let mut path = Path::new().move_to(clamped[0]);
    for &pt in &clamped[1..] {
        path = path.line_to(pt);
    }
    path.line_to([last[0], y_cut])
        .line_to([first[0], y_cut])
        .close()
}

fn circle_poly(center: [f32; 2], radius: f32, steps: usize) -> Vec<[f32; 2]> {
    (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
            [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
        })
        .collect()
}
