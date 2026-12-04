//! Multi-theme dual-mode design tokens (Catppuccin Frappé/Latte default + Aurora Mist,
//! Cloud & Iris, and Pastel Porcelain) with mathematical WCAG 2.1 contrast gates.

use meowoo_model::ColorTheme;
use rune::{Color, Family, Shadow, TextStyle};

pub const SIDEBAR_WIDTH: f32 = 224.0;
pub const TOOLBAR_HEIGHT: f32 = 52.0;
pub const DRAWER_WIDTH: f32 = 360.0;
pub const FLYOUT_WIDTH: f32 = 340.0;

pub const R_SM: f32 = 6.0;
pub const R_MD: f32 = 10.0;
pub const R_LG: f32 = 14.0;

/// Soft-clip edge fade widths (in points) for scrollable list viewports.
pub const LIST_FADE_TOP: f32 = 8.0;
pub const LIST_FADE_BOTTOM: f32 = 10.0;

/// Semantic critically damped (`bounce = 0.0`) motion springs tuned for macOS utility UI:
/// crisp response, smooth velocity-preserving retargeting, zero overshoot, and zero idle redraws.
pub mod motion {
    use rune::Spring;

    /// Small interactive controls answering a click: segmented pills, switches, and active fills.
    pub const CONTROL: Spring = Spring::new(0.22, 0.0);
    /// Active navigation indicator bar gliding smoothly between sidebar items.
    pub const INDICATOR: Spring = Spring::new(0.24, 0.0);
    /// Restrained surface/panel motion (drawer and panel-scale transitions).
    pub const SURFACE: Spring = Spring::new(0.26, 0.0);
}

/// Official Catppuccin Frappé 26-color palette (sRGB bytes — lightest Catppuccin dark flavor).
#[allow(dead_code)]
mod frappe {
    pub const CRUST: (u8, u8, u8) = (0x23, 0x26, 0x34);
    pub const MANTLE: (u8, u8, u8) = (0x29, 0x2c, 0x3c);
    pub const BASE: (u8, u8, u8) = (0x30, 0x34, 0x46);
    pub const SURFACE0: (u8, u8, u8) = (0x41, 0x45, 0x59);
    pub const SURFACE1: (u8, u8, u8) = (0x51, 0x57, 0x6d);
    pub const SURFACE2: (u8, u8, u8) = (0x62, 0x68, 0x80);
    pub const OVERLAY0: (u8, u8, u8) = (0x73, 0x79, 0x94);
    pub const OVERLAY1: (u8, u8, u8) = (0x83, 0x8b, 0xa7);
    pub const OVERLAY2: (u8, u8, u8) = (0x94, 0x9c, 0xbb);
    pub const SUBTEXT0: (u8, u8, u8) = (0xa5, 0xad, 0xce);
    pub const SUBTEXT1: (u8, u8, u8) = (0xb5, 0xbf, 0xe2);
    pub const TEXT: (u8, u8, u8) = (0xc6, 0xd0, 0xf5);
    pub const MAUVE: (u8, u8, u8) = (0xca, 0x9e, 0xe6);
    pub const LAVENDER: (u8, u8, u8) = (0xba, 0xbb, 0xf1);
    pub const BLUE: (u8, u8, u8) = (0x8c, 0xaa, 0xee);
    pub const SAPPHIRE: (u8, u8, u8) = (0x85, 0xc1, 0xdc);
    pub const SKY: (u8, u8, u8) = (0x99, 0xd1, 0xdb);
    pub const TEAL: (u8, u8, u8) = (0x81, 0xc8, 0xbe);
    pub const GREEN: (u8, u8, u8) = (0xa6, 0xd1, 0x89);
    pub const YELLOW: (u8, u8, u8) = (0xe5, 0xc8, 0x90);
    pub const PEACH: (u8, u8, u8) = (0xef, 0x9f, 0x76);
    pub const MAROON: (u8, u8, u8) = (0xea, 0x99, 0x9c);
    pub const RED: (u8, u8, u8) = (0xe7, 0x82, 0x84);
    pub const PINK: (u8, u8, u8) = (0xf4, 0xb8, 0xe4);
    pub const FLAMINGO: (u8, u8, u8) = (0xee, 0xbe, 0xbe);
    pub const ROSEWATER: (u8, u8, u8) = (0xf2, 0xd5, 0xcf);
}

/// Official Catppuccin Latte 26-color palette (sRGB bytes).
#[allow(dead_code)]
mod latte {
    pub const CRUST: (u8, u8, u8) = (0xdc, 0xe0, 0xe8);
    pub const MANTLE: (u8, u8, u8) = (0xe6, 0xe9, 0xef);
    pub const BASE: (u8, u8, u8) = (0xef, 0xf1, 0xf5);
    pub const SURFACE0: (u8, u8, u8) = (0xcc, 0xd0, 0xda);
    pub const SURFACE1: (u8, u8, u8) = (0xbc, 0xc0, 0xcc);
    pub const SURFACE2: (u8, u8, u8) = (0xac, 0xb0, 0xbe);
    pub const OVERLAY0: (u8, u8, u8) = (0x9c, 0xa0, 0xb0);
    pub const OVERLAY1: (u8, u8, u8) = (0x8c, 0x8f, 0xa1);
    pub const OVERLAY2: (u8, u8, u8) = (0x7c, 0x7f, 0x93);
    pub const SUBTEXT0: (u8, u8, u8) = (0x6c, 0x6f, 0x85);
    pub const SUBTEXT1: (u8, u8, u8) = (0x5c, 0x5f, 0x77);
    pub const TEXT: (u8, u8, u8) = (0x4c, 0x4f, 0x69);
    pub const MAUVE: (u8, u8, u8) = (0x88, 0x39, 0xef);
    pub const LAVENDER: (u8, u8, u8) = (0x72, 0x87, 0xfd);
    pub const BLUE: (u8, u8, u8) = (0x1e, 0x66, 0xf5);
    pub const SAPPHIRE: (u8, u8, u8) = (0x20, 0x9f, 0xb5);
    pub const SKY: (u8, u8, u8) = (0x04, 0xa5, 0xe5);
    pub const TEAL: (u8, u8, u8) = (0x17, 0x92, 0x99);
    pub const GREEN: (u8, u8, u8) = (0x40, 0xa0, 0x2b);
    pub const YELLOW: (u8, u8, u8) = (0xdf, 0x8e, 0x1d);
    pub const PEACH: (u8, u8, u8) = (0xfe, 0x64, 0x0b);
    pub const MAROON: (u8, u8, u8) = (0xe6, 0x45, 0x53);
    pub const RED: (u8, u8, u8) = (0xd2, 0x0f, 0x39);
    pub const PINK: (u8, u8, u8) = (0xea, 0x76, 0xcb);
    pub const FLAMINGO: (u8, u8, u8) = (0xdd, 0x78, 0x78);
    pub const ROSEWATER: (u8, u8, u8) = (0xdc, 0x8a, 0x78);
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Enables multi-pastel ambient glows, segmented 3-stop chart curves, and gradient accents.
    pub multi_pastel: bool,

    pub win: Color,
    pub side_top: Color,
    pub side_bot: Color,
    pub card_top: Color,
    pub card_bot: Color,
    pub card_hover: Color,
    pub pop: Color,
    pub pop_tile: Color,
    pub pop_tile_hover: Color,
    pub field_bg: Color,
    pub seg_bg: Color,
    pub seg_on: Color,
    pub switch_off: Color,
    pub knob: Color,
    pub knob_on: Color,
    pub hl: Color,
    pub line: Color,
    pub line2: Color,
    pub line3: Color,
    /// Calibrated hairline tokens for sRGB-blended dashed outlines, prominent fields, and step rings.
    pub dashed_line: Color,
    pub field_line: Color,
    pub step_line: Color,
    pub nav_hover: Color,
    pub nav_active: Color,
    pub row_hover: Color,
    pub chip_bg: Color,
    pub tag_bg: Color,
    pub bar_track: Color,

    pub ink: Color,
    pub ink2: Color,
    pub ink3: Color,

    pub accent: Color,
    pub accent_fill: Color,
    pub accent_2: Color,
    pub accent_text: Color,
    pub accent_ink: Color,
    pub accent_soft: Color,
    pub accent_line: Color,
    pub accent_grad_start: Color,
    pub accent_grad_end: Color,

    pub up: Color,
    pub up_ink: Color,
    pub good: Color,
    pub good_ink: Color,
    pub good_soft: Color,
    pub warn: Color,
    pub warn_ink: Color,
    pub warn_soft: Color,
    pub bad: Color,
    pub bad_ink: Color,
    pub bad_soft: Color,
    pub bad_row: Color,
    pub info: Color,
    pub info_ink: Color,
    pub info_soft: Color,

    /// 3-stop horizontal gradient colors for download traffic curves and filled areas.
    pub chart_stops: [Color; 3],
    /// 3-stop ambient glow colors for sidebar, topbar, and menubar header auras.
    pub aura_stops: [Color; 3],
    /// Semantic rule-hit progress bar colors: [proxy/default, direct, ai, media/group, reject].
    pub rule_bar_colors: [Color; 5],
    /// Signature 4-dot swatch preview colors (3 primary gradient stops + upload/mint tone).
    pub preview_dots: [Color; 4],

    shadow_base: (u8, u8, u8),

    pub card_shadow: Option<Shadow>,
}

fn srgb_u8_to_linear(v: u8) -> f32 {
    srgb_to_linear(f32::from(v) / 255.0)
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub(crate) fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Interpolates between two `rune::Color`s in perceptual sRGB space so pastel gradients stay vibrant.
#[must_use]
pub(crate) fn lerp_srgb(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let mix = |ca: f32, cb: f32| {
        let s = linear_to_srgb(ca) * (1.0 - t) + linear_to_srgb(cb) * t;
        srgb_to_linear(s)
    };
    Color {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: a.a * (1.0 - t) + b.a * t,
    }
}

/// Evaluates a smooth 3-stop horizontal gradient at normalized `t` in `0.0..=1.0`.
#[must_use]
pub(crate) fn sample_tri_gradient(stops: [Color; 3], t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.5 {
        lerp_srgb(stops[0], stops[1], t * 2.0)
    } else {
        lerp_srgb(stops[1], stops[2], (t - 0.5) * 2.0)
    }
}

/// WCAG 2.1 relative luminance for a linear-light `rune::Color`.
fn relative_luminance(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

fn contrast_ratio(fg: Color, bg: Color) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: srgb_u8_to_linear(r),
        g: srgb_u8_to_linear(g),
        b: srgb_u8_to_linear(b),
        a: 1.0,
    }
}

fn rgb_tuple((r, g, b): (u8, u8, u8)) -> Color {
    rgb(r, g, b)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: srgb_u8_to_linear(r),
        g: srgb_u8_to_linear(g),
        b: srgb_u8_to_linear(b),
        a,
    }
}

fn overlay((r, g, b): (u8, u8, u8), css_alpha: f32) -> Color {
    rgba(r, g, b, css_alpha.clamp(0.0, 1.0))
}

/// Neutral translucent Frappé Text (`#c6d0f5`) overlay for Rune's default `srgb_blend = true`.
fn white_on_dark(css_alpha: f32) -> Color {
    overlay(frappe::TEXT, css_alpha)
}

/// Neutral translucent Latte Text (`#4c4f69`) overlay for Rune's default `srgb_blend = true`.
fn black_on_light(css_alpha: f32) -> Color {
    overlay(latte::TEXT, css_alpha)
}

/// Colored soft-tint overlay for dark surfaces under Rune's default `srgb_blend = true`.
fn tint_dark(c: (u8, u8, u8), css_alpha: f32) -> Color {
    overlay(c, css_alpha)
}

/// Colored soft-tint overlay for light surfaces under Rune's default `srgb_blend = true`.
fn tint_light(c: (u8, u8, u8), css_alpha: f32) -> Color {
    overlay(c, css_alpha)
}

impl Palette {
    /// Resolves any of the 4 orthogonal [`ColorTheme`] presets in dark or light mode.
    #[must_use]
    pub fn resolve(preset: ColorTheme, dark: bool) -> Self {
        match (preset, dark) {
            (ColorTheme::Catppuccin, true) => Self::dark(),
            (ColorTheme::Catppuccin, false) => Self::light(),
            (ColorTheme::AuroraMist, true) => Self::aurora_mist_dark(),
            (ColorTheme::AuroraMist, false) => Self::aurora_mist_light(),
            (ColorTheme::CloudIris, true) => Self::cloud_iris_dark(),
            (ColorTheme::CloudIris, false) => Self::cloud_iris_light(),
            (ColorTheme::PastelPorcelain, true) => Self::pastel_porcelain_dark(),
            (ColorTheme::PastelPorcelain, false) => Self::pastel_porcelain_light(),
        }
    }

    /// Catppuccin Frappé (lightest dark flavor) palette with Mauve (`#ca9ee6`) primary accent.
    #[must_use]
    pub fn dark() -> Self {
        let mauve = rgb_tuple(frappe::MAUVE);
        let lavender = rgb_tuple(frappe::LAVENDER);
        let pink = rgb_tuple(frappe::PINK);
        let sapphire = rgb_tuple(frappe::SAPPHIRE);
        Self {
            dark: true,
            multi_pastel: false,
            win: rgb_tuple(frappe::MANTLE),
            side_top: rgb_tuple(frappe::CRUST),
            side_bot: rgb_tuple(frappe::CRUST),
            card_top: rgb_tuple(frappe::BASE),
            card_bot: rgb_tuple(frappe::BASE),
            card_hover: rgb_tuple(frappe::SURFACE0),
            pop: rgb_tuple(frappe::BASE),
            pop_tile: rgb_tuple(frappe::SURFACE0),
            pop_tile_hover: rgb_tuple(frappe::SURFACE1),
            field_bg: rgb_tuple(frappe::CRUST),
            seg_bg: white_on_dark(0.05),
            seg_on: rgb_tuple(frappe::SURFACE0),
            switch_off: rgb_tuple(frappe::SURFACE1),
            knob: rgb_tuple(frappe::SUBTEXT1),
            knob_on: rgb_tuple(frappe::CRUST),
            hl: white_on_dark(0.04),
            line: white_on_dark(0.08),
            line2: white_on_dark(0.13),
            line3: white_on_dark(0.20),
            dashed_line: overlay(frappe::OVERLAY0, 0.32),
            field_line: overlay(frappe::SURFACE2, 0.55),
            step_line: overlay(frappe::OVERLAY0, 0.45),
            nav_hover: white_on_dark(0.05),
            nav_active: white_on_dark(0.09),
            row_hover: white_on_dark(0.04),
            chip_bg: white_on_dark(0.09),
            tag_bg: white_on_dark(0.065),
            bar_track: white_on_dark(0.09),

            ink: rgb_tuple(frappe::TEXT),
            ink2: rgb_tuple(frappe::SUBTEXT1),
            ink3: rgb_tuple(frappe::SUBTEXT1),

            accent: mauve,
            accent_fill: mauve,
            accent_2: lavender,
            accent_text: rgb(0xde, 0xc2, 0xf5),
            accent_ink: rgb_tuple(frappe::CRUST),
            accent_soft: tint_dark(frappe::MAUVE, 0.10),
            accent_line: overlay(frappe::MAUVE, 0.42),
            accent_grad_start: mauve,
            accent_grad_end: mauve,

            up: sapphire,
            up_ink: rgb_tuple(frappe::SUBTEXT1),
            good: rgb_tuple(frappe::GREEN),
            good_ink: rgb(0xc1, 0xdf, 0xac),
            good_soft: tint_dark(frappe::GREEN, 0.14),
            warn: rgb_tuple(frappe::YELLOW),
            warn_ink: rgb(0xea, 0xd4, 0xa7),
            warn_soft: tint_dark(frappe::YELLOW, 0.14),
            bad: rgb_tuple(frappe::RED),
            bad_ink: rgb(0xf1, 0xb8, 0xb9),
            bad_soft: tint_dark(frappe::RED, 0.09),
            bad_row: tint_dark(frappe::RED, 0.06),
            info: rgb_tuple(frappe::BLUE),
            info_ink: rgb(0xc2, 0xd2, 0xf6),
            info_soft: tint_dark(frappe::BLUE, 0.15),

            chart_stops: [mauve, mauve, mauve],
            aura_stops: [lavender, mauve, pink],
            rule_bar_colors: [
                mauve,
                rgb_tuple(frappe::SUBTEXT0).alpha(0.55),
                mauve,
                mauve,
                mauve,
            ],
            preview_dots: [lavender, mauve, pink, sapphire],
            shadow_base: frappe::CRUST,

            card_shadow: None,
        }
    }

    /// Catppuccin Latte (light) palette with Mauve (`#8839ef`) primary accent.
    #[must_use]
    pub fn light() -> Self {
        let mauve = rgb_tuple(latte::MAUVE);
        let lavender = rgb_tuple(latte::LAVENDER);
        let pink = rgb_tuple(latte::PINK);
        let sapphire = rgb_tuple(latte::SAPPHIRE);
        Self {
            dark: false,
            multi_pastel: false,
            win: rgb_tuple(latte::BASE),
            side_top: rgb_tuple(latte::MANTLE),
            side_bot: rgb_tuple(latte::MANTLE),
            card_top: rgb(0xff, 0xff, 0xff),
            card_bot: rgb(0xf8, 0xf9, 0xfc),
            card_hover: rgb_tuple(latte::BASE),
            pop: rgb_tuple(latte::BASE),
            pop_tile: rgb(0xff, 0xff, 0xff),
            pop_tile_hover: rgb(0xf8, 0xf9, 0xfc),
            field_bg: rgb(0xff, 0xff, 0xff),
            seg_bg: black_on_light(0.055),
            seg_on: rgb(0xff, 0xff, 0xff),
            switch_off: rgb_tuple(latte::SURFACE1),
            knob: rgb(0xff, 0xff, 0xff),
            knob_on: rgb_tuple(latte::BASE),
            hl: rgba(255, 255, 255, 0.90),
            line: black_on_light(0.08),
            line2: black_on_light(0.13),
            line3: black_on_light(0.20),
            dashed_line: overlay(latte::SURFACE2, 0.50),
            field_line: overlay(latte::SURFACE1, 0.85),
            step_line: overlay(latte::OVERLAY0, 0.55),
            nav_hover: black_on_light(0.045),
            nav_active: black_on_light(0.08),
            row_hover: black_on_light(0.035),
            chip_bg: black_on_light(0.075),
            tag_bg: black_on_light(0.05),
            bar_track: black_on_light(0.075),

            ink: rgb_tuple(latte::TEXT),
            ink2: rgb_tuple(latte::SUBTEXT1),
            ink3: rgb_tuple(latte::SUBTEXT1),

            accent: mauve,
            accent_fill: mauve,
            accent_2: rgb(0x74, 0x29, 0xdc),
            accent_text: rgb(0x74, 0x29, 0xdc),
            accent_ink: rgb(0xff, 0xff, 0xff),
            accent_soft: tint_light(latte::MAUVE, 0.09),
            accent_line: overlay(latte::MAUVE, 0.38),
            accent_grad_start: mauve,
            accent_grad_end: mauve,

            up: sapphire,
            up_ink: rgb_tuple(latte::SUBTEXT1),
            good: rgb_tuple(latte::GREEN),
            good_ink: rgb_tuple(latte::TEXT),
            good_soft: tint_light(latte::GREEN, 0.11),
            warn: rgb_tuple(latte::YELLOW),
            warn_ink: rgb_tuple(latte::TEXT),
            warn_soft: tint_light(latte::YELLOW, 0.16),
            bad: rgb_tuple(latte::RED),
            bad_ink: rgb(0xb8, 0x0c, 0x31),
            bad_soft: tint_light(latte::RED, 0.09),
            bad_row: tint_light(latte::RED, 0.05),
            info: rgb_tuple(latte::BLUE),
            info_ink: rgb_tuple(latte::TEXT),
            info_soft: tint_light(latte::BLUE, 0.10),

            chart_stops: [mauve, mauve, mauve],
            aura_stops: [lavender, mauve, pink],
            rule_bar_colors: [
                mauve,
                rgb_tuple(latte::SUBTEXT1).alpha(0.55),
                mauve,
                mauve,
                mauve,
            ],
            preview_dots: [lavender, mauve, pink, sapphire],
            shadow_base: latte::TEXT,

            card_shadow: Some(Shadow {
                x: 0.0,
                y: 2.0,
                blur: 8.0,
                spread: -3.0,
                color: overlay(latte::TEXT, 0.12),
                inset: false,
            }),
        }
    }

    /// 晨曦极光 · Light: porcelain white + lavender blue (`#789BF8`) -> soft lilac (`#A78BFA`)
    /// -> dawn pink (`#E792C4`) + mint teal (`#5BC5B8`).
    #[must_use]
    pub fn aurora_mist_light() -> Self {
        let ink_base = (0x26, 0x29, 0x42);
        let sky = (0x78, 0x9b, 0xf8);
        let lilac = (0xa7, 0x8b, 0xfa);
        let pink = (0xe7, 0x92, 0xc4);
        let mint = (0x5b, 0xc5, 0xb8);
        let accent_fill_rgb = (0x67, 0x56, 0xe3);

        Self {
            dark: false,
            multi_pastel: true,
            win: rgb(0xf4, 0xf5, 0xfb),
            side_top: rgb(0xeb, 0xf0, 0xfc),
            side_bot: rgb(0xf4, 0xec, 0xf6),
            card_top: rgb(0xff, 0xff, 0xff),
            card_bot: rgb(0xfb, 0xfa, 0xfe),
            card_hover: rgb(0xf5, 0xf4, 0xfc),
            pop: rgb(0xf6, 0xf5, 0xfc),
            pop_tile: rgb(0xff, 0xff, 0xff),
            pop_tile_hover: rgb(0xf9, 0xf7, 0xfe),
            field_bg: rgb(0xff, 0xff, 0xff),
            seg_bg: overlay(ink_base, 0.055),
            seg_on: rgb(0xff, 0xff, 0xff),
            switch_off: rgb(0xc2, 0xc6, 0xd8),
            knob: rgb(0xff, 0xff, 0xff),
            knob_on: rgb(0xff, 0xff, 0xff),
            hl: rgba(255, 255, 255, 0.92),
            line: overlay(ink_base, 0.08),
            line2: overlay(ink_base, 0.13),
            line3: overlay(ink_base, 0.21),
            dashed_line: overlay((0x96, 0x9b, 0xb8), 0.55),
            field_line: overlay((0xb4, 0xb8, 0xd1), 0.85),
            step_line: overlay((0x8e, 0x93, 0xb0), 0.55),
            nav_hover: overlay(ink_base, 0.045),
            nav_active: overlay(sky, 0.14),
            row_hover: overlay(ink_base, 0.035),
            chip_bg: overlay(ink_base, 0.075),
            tag_bg: overlay(ink_base, 0.05),
            bar_track: overlay(ink_base, 0.075),

            ink: rgb_tuple(ink_base),
            ink2: rgb(0x46, 0x4b, 0x6b),
            ink3: rgb(0x55, 0x5a, 0x7a),

            accent: rgb(0x58, 0x46, 0xd2),
            accent_fill: rgb_tuple(accent_fill_rgb),
            accent_2: rgb(0x52, 0x41, 0xc8),
            accent_text: rgb(0x4f, 0x3e, 0xc4),
            accent_ink: rgb(0xff, 0xff, 0xff),
            accent_soft: tint_light(lilac, 0.13),
            accent_line: overlay(sky, 0.48),
            accent_grad_start: rgb(0x5e, 0x7b, 0xee),
            accent_grad_end: rgb(0x88, 0x65, 0xec),

            up: rgb(0x28, 0x97, 0x8a),
            up_ink: rgb(0x46, 0x4b, 0x6b),
            good: rgb(0x26, 0x94, 0x7a),
            good_ink: rgb(0x16, 0x62, 0x51),
            good_soft: tint_light(mint, 0.17),
            warn: rgb(0xc4, 0x79, 0x1c),
            warn_ink: rgb(0x7c, 0x49, 0x09),
            warn_soft: tint_light((0xf2, 0xb8, 0x68), 0.21),
            bad: rgb(0xcf, 0x45, 0x75),
            bad_ink: rgb(0x9b, 0x1e, 0x4c),
            bad_soft: tint_light(pink, 0.18),
            bad_row: tint_light(pink, 0.08),
            info: rgb(0x47, 0x72, 0xe0),
            info_ink: rgb(0x24, 0x49, 0xad),
            info_soft: tint_light(sky, 0.15),

            chart_stops: [
                rgb(0x59, 0x7c, 0xeb),
                rgb(0x8b, 0x6b, 0xf0),
                rgb(0xcf, 0x5b, 0x9e),
            ],
            aura_stops: [rgb_tuple(sky), rgb_tuple(lilac), rgb_tuple(pink)],
            rule_bar_colors: [
                rgb(0x7b, 0x68, 0xee),
                rgb(0x46, 0x80, 0xdc),
                rgb(0xcc, 0x58, 0x9b),
                rgb(0x8e, 0x6c, 0xe6),
                rgb(0xd4, 0x65, 0x60),
            ],
            preview_dots: [
                rgb_tuple(sky),
                rgb_tuple(lilac),
                rgb_tuple(pink),
                rgb_tuple(mint),
            ],
            shadow_base: ink_base,

            card_shadow: Some(Shadow {
                x: 0.0,
                y: 2.0,
                blur: 10.0,
                spread: -3.0,
                color: overlay(ink_base, 0.11),
                inset: false,
            }),
        }
    }

    /// 晨曦极光 · Dark: deep indigo-violet grey (`#131420`) + sky blue (`#89B4FA`)
    /// -> lilac (`#CBA6F7`) -> rose pink (`#F5B8DA`) + mint teal (`#94E2D5`).
    #[must_use]
    pub fn aurora_mist_dark() -> Self {
        let ink_base = (0xe6, 0xe8, 0xfa);
        let sky = (0x89, 0xb4, 0xfa);
        let lilac = (0xcb, 0xa6, 0xf7);
        let pink = (0xf5, 0xb8, 0xda);
        let mint = (0x94, 0xe2, 0xd5);
        let crust = (0x0e, 0x0f, 0x1a);

        Self {
            dark: true,
            multi_pastel: true,
            win: rgb(0x13, 0x14, 0x20),
            side_top: rgb(0x16, 0x18, 0x29),
            side_bot: rgb(0x12, 0x13, 0x1f),
            card_top: rgb(0x1b, 0x1d, 0x2f),
            card_bot: rgb(0x18, 0x1a, 0x2a),
            card_hover: rgb(0x25, 0x28, 0x40),
            pop: rgb(0x19, 0x1b, 0x2c),
            pop_tile: rgb(0x22, 0x25, 0x3b),
            pop_tile_hover: rgb(0x2c, 0x30, 0x4b),
            field_bg: rgb(0x10, 0x11, 0x1c),
            seg_bg: overlay(ink_base, 0.055),
            seg_on: rgb(0x2a, 0x2e, 0x47),
            switch_off: rgb(0x3a, 0x3f, 0x5c),
            knob: rgb(0xc4, 0xc9, 0xe4),
            knob_on: rgb_tuple(crust),
            hl: overlay(ink_base, 0.045),
            line: overlay(ink_base, 0.085),
            line2: overlay(ink_base, 0.14),
            line3: overlay(ink_base, 0.22),
            dashed_line: overlay((0x74, 0x7a, 0x99), 0.36),
            field_line: overlay((0x5b, 0x60, 0x7e), 0.58),
            step_line: overlay((0x74, 0x7a, 0x99), 0.48),
            nav_hover: overlay(ink_base, 0.055),
            nav_active: overlay(sky, 0.15),
            row_hover: overlay(ink_base, 0.04),
            chip_bg: overlay(ink_base, 0.095),
            tag_bg: overlay(ink_base, 0.065),
            bar_track: overlay(ink_base, 0.095),

            ink: rgb_tuple(ink_base),
            ink2: rgb(0xbd, 0xc2, 0xe0),
            ink3: rgb(0xa3, 0xa9, 0xcb),

            accent: rgb_tuple(lilac),
            accent_fill: rgb_tuple(lilac),
            accent_2: rgb_tuple(sky),
            accent_text: rgb(0xd8, 0xbc, 0xfa),
            accent_ink: rgb_tuple(crust),
            accent_soft: tint_dark(lilac, 0.14),
            accent_line: overlay(lilac, 0.44),
            accent_grad_start: rgb_tuple(sky),
            accent_grad_end: rgb_tuple(lilac),

            up: rgb_tuple(mint),
            up_ink: rgb(0xc7, 0xd0, 0xec),
            good: rgb_tuple(mint),
            good_ink: rgb_tuple(mint),
            good_soft: tint_dark(mint, 0.14),
            warn: rgb(0xf8, 0xd8, 0x9c),
            warn_ink: rgb(0xf8, 0xd8, 0x9c),
            warn_soft: tint_dark((0xf8, 0xd8, 0x9c), 0.14),
            bad: rgb(0xf5, 0x9a, 0xb8),
            bad_ink: rgb(0xf8, 0xab, 0xc5),
            bad_soft: tint_dark((0xf5, 0x9a, 0xb8), 0.12),
            bad_row: tint_dark((0xf5, 0x9a, 0xb8), 0.06),
            info: rgb_tuple(sky),
            info_ink: rgb(0x9d, 0xc2, 0xfc),
            info_soft: tint_dark(sky, 0.15),

            chart_stops: [rgb_tuple(sky), rgb_tuple(lilac), rgb_tuple(pink)],
            aura_stops: [rgb_tuple(sky), rgb_tuple(lilac), rgb_tuple(pink)],
            rule_bar_colors: [
                rgb_tuple(lilac),
                rgb_tuple(sky),
                rgb_tuple(pink),
                rgb(0xb4, 0xbe, 0xfe),
                rgb(0xf6, 0xb5, 0x9e),
            ],
            preview_dots: [
                rgb_tuple(sky),
                rgb_tuple(lilac),
                rgb_tuple(pink),
                rgb_tuple(mint),
            ],
            shadow_base: crust,

            card_shadow: None,
        }
    }

    /// 晴空薄雾 · Light: cool cloud white + glacier sky (`#4AA8E8`) -> iris blue (`#788BF6`)
    /// -> soft lilac (`#AC92F8`) + sea-salt mint (`#45C4A0`).
    #[must_use]
    pub fn cloud_iris_light() -> Self {
        let ink_base = (0x1e, 0x2b, 0x3e);
        let glacier = (0x4a, 0xa8, 0xe8);
        let iris = (0x78, 0x8b, 0xf6);
        let lilac = (0xac, 0x92, 0xf8);
        let mint = (0x45, 0xc4, 0xa0);

        Self {
            dark: false,
            multi_pastel: true,
            win: rgb(0xf1, 0xf6, 0xfc),
            side_top: rgb(0xe3, 0xee, 0xfa),
            side_bot: rgb(0xed, 0xf4, 0xfb),
            card_top: rgb(0xff, 0xff, 0xff),
            card_bot: rgb(0xf8, 0xfb, 0xff),
            card_hover: rgb(0xf2, 0xf7, 0xfd),
            pop: rgb(0xf2, 0xf7, 0xfc),
            pop_tile: rgb(0xff, 0xff, 0xff),
            pop_tile_hover: rgb(0xf5, 0xfa, 0xff),
            field_bg: rgb(0xff, 0xff, 0xff),
            seg_bg: overlay(ink_base, 0.055),
            seg_on: rgb(0xff, 0xff, 0xff),
            switch_off: rgb(0xbd, 0xcb, 0xdc),
            knob: rgb(0xff, 0xff, 0xff),
            knob_on: rgb(0xff, 0xff, 0xff),
            hl: rgba(255, 255, 255, 0.92),
            line: overlay(ink_base, 0.08),
            line2: overlay(ink_base, 0.13),
            line3: overlay(ink_base, 0.21),
            dashed_line: overlay((0x8e, 0xa1, 0xb8), 0.55),
            field_line: overlay((0xac, 0xbe, 0xd4), 0.85),
            step_line: overlay((0x84, 0x98, 0xb0), 0.55),
            nav_hover: overlay(ink_base, 0.045),
            nav_active: overlay(glacier, 0.14),
            row_hover: overlay(ink_base, 0.035),
            chip_bg: overlay(ink_base, 0.075),
            tag_bg: overlay(ink_base, 0.05),
            bar_track: overlay(ink_base, 0.075),

            ink: rgb_tuple(ink_base),
            ink2: rgb(0x3e, 0x50, 0x68),
            ink3: rgb(0x4d, 0x60, 0x78),

            accent: rgb(0x28, 0x60, 0xc8),
            accent_fill: rgb(0x33, 0x70, 0xdc),
            accent_2: rgb(0x25, 0x5c, 0xc2),
            accent_text: rgb(0x21, 0x57, 0xbd),
            accent_ink: rgb(0xff, 0xff, 0xff),
            accent_soft: tint_light(glacier, 0.13),
            accent_line: overlay(glacier, 0.46),
            accent_grad_start: rgb(0x2b, 0x8b, 0xd1),
            accent_grad_end: rgb(0x62, 0x77, 0xec),

            up: rgb(0x20, 0x96, 0x76),
            up_ink: rgb(0x3e, 0x50, 0x68),
            good: rgb(0x20, 0x96, 0x76),
            good_ink: rgb(0x11, 0x5f, 0x4a),
            good_soft: tint_light(mint, 0.18),
            warn: rgb(0xc2, 0x78, 0x19),
            warn_ink: rgb(0x78, 0x48, 0x06),
            warn_soft: tint_light((0xf0, 0xb9, 0x60), 0.22),
            bad: rgb(0xd0, 0x42, 0x64),
            bad_ink: rgb(0x9b, 0x19, 0x3b),
            bad_soft: tint_light((0xe5, 0x6e, 0x8a), 0.16),
            bad_row: tint_light((0xe5, 0x6e, 0x8a), 0.07),
            info: rgb(0x29, 0x76, 0xc7),
            info_ink: rgb(0x18, 0x4e, 0x8c),
            info_soft: tint_light(glacier, 0.16),

            chart_stops: [
                rgb(0x29, 0x8a, 0xd1),
                rgb(0x61, 0x76, 0xeb),
                rgb(0x8e, 0x6e, 0xeb),
            ],
            aura_stops: [rgb_tuple(glacier), rgb_tuple(mint), rgb_tuple(lilac)],
            rule_bar_colors: [
                rgb(0x61, 0x76, 0xeb),
                rgb(0x29, 0x8a, 0xd1),
                rgb(0x20, 0x96, 0x76),
                rgb(0x8e, 0x6e, 0xeb),
                rgb(0xcf, 0x5b, 0x7b),
            ],
            preview_dots: [
                rgb_tuple(glacier),
                rgb_tuple(iris),
                rgb_tuple(lilac),
                rgb_tuple(mint),
            ],
            shadow_base: ink_base,

            card_shadow: Some(Shadow {
                x: 0.0,
                y: 2.0,
                blur: 10.0,
                spread: -3.0,
                color: overlay(ink_base, 0.11),
                inset: false,
            }),
        }
    }

    /// 晴空薄雾 · Dark: deep sea graphite blue (`#101624`) + glacier cyan (`#74C7EC`)
    /// -> iris blue (`#89B4FA`) -> pale lilac (`#BEB2FF`) + sea-salt mint (`#7ADBC0`).
    #[must_use]
    pub fn cloud_iris_dark() -> Self {
        let ink_base = (0xe2, 0xec, 0xf8);
        let cyan = (0x74, 0xc7, 0xec);
        let iris = (0x89, 0xb4, 0xfa);
        let lilac = (0xbe, 0xb2, 0xff);
        let mint = (0x7a, 0xdb, 0xc0);
        let crust = (0x0b, 0x10, 0x1c);

        Self {
            dark: true,
            multi_pastel: true,
            win: rgb(0x10, 0x16, 0x24),
            side_top: rgb(0x14, 0x1d, 0x30),
            side_bot: rgb(0x0f, 0x15, 0x22),
            card_top: rgb(0x17, 0x20, 0x33),
            card_bot: rgb(0x14, 0x1c, 0x2d),
            card_hover: rgb(0x20, 0x2c, 0x45),
            pop: rgb(0x15, 0x1e, 0x30),
            pop_tile: rgb(0x1e, 0x2a, 0x42),
            pop_tile_hover: rgb(0x27, 0x35, 0x52),
            field_bg: rgb(0x0c, 0x11, 0x1d),
            seg_bg: overlay(ink_base, 0.055),
            seg_on: rgb(0x24, 0x32, 0x4e),
            switch_off: rgb(0x32, 0x41, 0x5e),
            knob: rgb(0xbb, 0xcc, 0xe2),
            knob_on: rgb_tuple(crust),
            hl: overlay(ink_base, 0.045),
            line: overlay(ink_base, 0.085),
            line2: overlay(ink_base, 0.14),
            line3: overlay(ink_base, 0.22),
            dashed_line: overlay((0x68, 0x7e, 0x9c), 0.36),
            field_line: overlay((0x50, 0x65, 0x85), 0.58),
            step_line: overlay((0x68, 0x7e, 0x9c), 0.48),
            nav_hover: overlay(ink_base, 0.055),
            nav_active: overlay(cyan, 0.14),
            row_hover: overlay(ink_base, 0.04),
            chip_bg: overlay(ink_base, 0.095),
            tag_bg: overlay(ink_base, 0.065),
            bar_track: overlay(ink_base, 0.095),

            ink: rgb_tuple(ink_base),
            ink2: rgb(0xb4, 0xc6, 0xde),
            ink3: rgb(0x9a, 0xaf, 0xcc),

            accent: rgb_tuple(cyan),
            accent_fill: rgb_tuple(cyan),
            accent_2: rgb_tuple(iris),
            accent_text: rgb(0x92, 0xd4, 0xf2),
            accent_ink: rgb_tuple(crust),
            accent_soft: tint_dark(cyan, 0.14),
            accent_line: overlay(cyan, 0.44),
            accent_grad_start: rgb_tuple(cyan),
            accent_grad_end: rgb_tuple(iris),

            up: rgb_tuple(mint),
            up_ink: rgb(0xc0, 0xd4, 0xea),
            good: rgb_tuple(mint),
            good_ink: rgb_tuple(mint),
            good_soft: tint_dark(mint, 0.14),
            warn: rgb(0xf5, 0xd6, 0x93),
            warn_ink: rgb(0xf5, 0xd6, 0x93),
            warn_soft: tint_dark((0xf5, 0xd6, 0x93), 0.14),
            bad: rgb(0xf2, 0x99, 0xb0),
            bad_ink: rgb(0xf7, 0xaa, 0xbe),
            bad_soft: tint_dark((0xf2, 0x99, 0xb0), 0.12),
            bad_row: tint_dark((0xf2, 0x99, 0xb0), 0.06),
            info: rgb_tuple(iris),
            info_ink: rgb(0x9d, 0xc2, 0xfb),
            info_soft: tint_dark(iris, 0.15),

            chart_stops: [rgb_tuple(cyan), rgb_tuple(iris), rgb_tuple(lilac)],
            aura_stops: [rgb_tuple(cyan), rgb_tuple(mint), rgb_tuple(lilac)],
            rule_bar_colors: [
                rgb_tuple(iris),
                rgb_tuple(cyan),
                rgb_tuple(mint),
                rgb_tuple(lilac),
                rgb(0xf2, 0x99, 0xb0),
            ],
            preview_dots: [
                rgb_tuple(cyan),
                rgb_tuple(iris),
                rgb_tuple(lilac),
                rgb_tuple(mint),
            ],
            shadow_base: crust,

            card_shadow: None,
        }
    }

    /// 拿铁柔彩 · Light: cream porcelain (`#FAF8F6`) + dusty lilac (`#A28BE5`)
    /// -> rose pink (`#DF93B8`) -> peach apricot (`#EFA98E`) + sage green (`#68B49A`).
    #[must_use]
    pub fn pastel_porcelain_light() -> Self {
        let ink_base = (0x2e, 0x27, 0x33);
        let lilac = (0xa2, 0x8b, 0xe5);
        let rose = (0xdf, 0x93, 0xb8);
        let peach = (0xef, 0xa9, 0x8e);
        let sage = (0x68, 0xb4, 0x9a);

        Self {
            dark: false,
            multi_pastel: true,
            win: rgb(0xfa, 0xf8, 0xf6),
            side_top: rgb(0xf1, 0xec, 0xf6),
            side_bot: rgb(0xf7, 0xef, 0xea),
            card_top: rgb(0xff, 0xff, 0xff),
            card_bot: rgb(0xfc, 0xf9, 0xf7),
            card_hover: rgb(0xf8, 0xf4, 0xf3),
            pop: rgb(0xf8, 0xf4, 0xf2),
            pop_tile: rgb(0xff, 0xff, 0xff),
            pop_tile_hover: rgb(0xfb, 0xf7, 0xf5),
            field_bg: rgb(0xff, 0xff, 0xff),
            seg_bg: overlay(ink_base, 0.055),
            seg_on: rgb(0xff, 0xff, 0xff),
            switch_off: rgb(0xcf, 0xc7, 0xcc),
            knob: rgb(0xff, 0xff, 0xff),
            knob_on: rgb(0xff, 0xff, 0xff),
            hl: rgba(255, 255, 255, 0.92),
            line: overlay(ink_base, 0.08),
            line2: overlay(ink_base, 0.13),
            line3: overlay(ink_base, 0.21),
            dashed_line: overlay((0xa6, 0x9b, 0xaa), 0.55),
            field_line: overlay((0xc2, 0xb8, 0xc6), 0.85),
            step_line: overlay((0x9b, 0x90, 0xa0), 0.55),
            nav_hover: overlay(ink_base, 0.045),
            nav_active: overlay(lilac, 0.14),
            row_hover: overlay(ink_base, 0.035),
            chip_bg: overlay(ink_base, 0.075),
            tag_bg: overlay(ink_base, 0.05),
            bar_track: overlay(ink_base, 0.075),

            ink: rgb_tuple(ink_base),
            ink2: rgb(0x52, 0x47, 0x59),
            ink3: rgb(0x61, 0x55, 0x68),

            accent: rgb(0x6c, 0x4c, 0xb8),
            accent_fill: rgb(0x7c, 0x5c, 0xc7),
            accent_2: rgb(0x68, 0x48, 0xb3),
            accent_text: rgb(0x65, 0x45, 0xb0),
            accent_ink: rgb(0xff, 0xff, 0xff),
            accent_soft: tint_light(lilac, 0.13),
            accent_line: overlay(lilac, 0.45),
            accent_grad_start: rgb(0x84, 0x69, 0xd6),
            accent_grad_end: rgb(0xc4, 0x65, 0x95),

            up: rgb(0x36, 0x8f, 0x74),
            up_ink: rgb(0x52, 0x47, 0x59),
            good: rgb(0x36, 0x8f, 0x74),
            good_ink: rgb(0x1d, 0x5d, 0x4a),
            good_soft: tint_light(sage, 0.19),
            warn: rgb(0xbf, 0x72, 0x26),
            warn_ink: rgb(0x7a, 0x42, 0x0e),
            warn_soft: tint_light(peach, 0.24),
            bad: rgb(0xc4, 0x47, 0x6e),
            bad_ink: rgb(0x91, 0x1f, 0x44),
            bad_soft: tint_light(rose, 0.20),
            bad_row: tint_light(rose, 0.09),
            info: rgb(0x57, 0x73, 0xcf),
            info_ink: rgb(0x2d, 0x48, 0x9c),
            info_soft: tint_light(lilac, 0.15),

            chart_stops: [
                rgb(0x85, 0x6a, 0xd7),
                rgb(0xc7, 0x68, 0x98),
                rgb(0xd1, 0x74, 0x52),
            ],
            aura_stops: [rgb_tuple(lilac), rgb_tuple(rose), rgb_tuple(peach)],
            rule_bar_colors: [
                rgb(0x85, 0x6a, 0xd7),
                rgb(0x36, 0x8f, 0x74),
                rgb(0xc7, 0x68, 0x98),
                rgb(0xd1, 0x74, 0x52),
                rgb(0xc4, 0x59, 0x72),
            ],
            preview_dots: [
                rgb_tuple(lilac),
                rgb_tuple(rose),
                rgb_tuple(peach),
                rgb_tuple(sage),
            ],
            shadow_base: ink_base,

            card_shadow: Some(Shadow {
                x: 0.0,
                y: 2.0,
                blur: 10.0,
                spread: -3.0,
                color: overlay(ink_base, 0.10),
                inset: false,
            }),
        }
    }

    /// 拿铁柔彩 · Dark: warm charcoal cocoa (`#18161D`) + dusty lilac (`#BCA6F2`)
    /// -> rose pink (`#EDAAC9`) -> peach apricot (`#F6BFA5`) + sage green (`#94D3BA`).
    #[must_use]
    pub fn pastel_porcelain_dark() -> Self {
        let ink_base = (0xf2, 0xea, 0xef);
        let lilac = (0xbc, 0xa6, 0xf2);
        let rose = (0xed, 0xaa, 0xc9);
        let peach = (0xf6, 0xbf, 0xa5);
        let sage = (0x94, 0xd3, 0xba);
        let crust = (0x12, 0x10, 0x16);

        Self {
            dark: true,
            multi_pastel: true,
            win: rgb(0x18, 0x16, 0x1d),
            side_top: rgb(0x1f, 0x1b, 0x27),
            side_bot: rgb(0x19, 0x16, 0x1e),
            card_top: rgb(0x23, 0x1f, 0x2b),
            card_bot: rgb(0x1e, 0x1b, 0x25),
            card_hover: rgb(0x2e, 0x29, 0x39),
            pop: rgb(0x20, 0x1d, 0x28),
            pop_tile: rgb(0x2a, 0x26, 0x35),
            pop_tile_hover: rgb(0x36, 0x30, 0x43),
            field_bg: rgb(0x13, 0x11, 0x18),
            seg_bg: overlay(ink_base, 0.055),
            seg_on: rgb(0x32, 0x2d, 0x3f),
            switch_off: rgb(0x43, 0x3c, 0x51),
            knob: rgb(0xd4, 0xc8, 0xd6),
            knob_on: rgb_tuple(crust),
            hl: overlay(ink_base, 0.045),
            line: overlay(ink_base, 0.085),
            line2: overlay(ink_base, 0.14),
            line3: overlay(ink_base, 0.22),
            dashed_line: overlay((0x83, 0x77, 0x8a), 0.36),
            field_line: overlay((0x68, 0x5d, 0x70), 0.58),
            step_line: overlay((0x83, 0x77, 0x8a), 0.48),
            nav_hover: overlay(ink_base, 0.055),
            nav_active: overlay(lilac, 0.15),
            row_hover: overlay(ink_base, 0.04),
            chip_bg: overlay(ink_base, 0.095),
            tag_bg: overlay(ink_base, 0.065),
            bar_track: overlay(ink_base, 0.095),

            ink: rgb_tuple(ink_base),
            ink2: rgb(0xcc, 0xc1, 0xce),
            ink3: rgb(0xb3, 0xa7, 0xb8),

            accent: rgb_tuple(lilac),
            accent_fill: rgb_tuple(lilac),
            accent_2: rgb_tuple(rose),
            accent_text: rgb(0xd0, 0xbf, 0xf8),
            accent_ink: rgb_tuple(crust),
            accent_soft: tint_dark(lilac, 0.14),
            accent_line: overlay(lilac, 0.44),
            accent_grad_start: rgb_tuple(lilac),
            accent_grad_end: rgb_tuple(rose),

            up: rgb_tuple(sage),
            up_ink: rgb(0xd4, 0xc8, 0xd6),
            good: rgb_tuple(sage),
            good_ink: rgb_tuple(sage),
            good_soft: tint_dark(sage, 0.14),
            warn: rgb_tuple(peach),
            warn_ink: rgb(0xf8, 0xcb, 0xb5),
            warn_soft: tint_dark(peach, 0.14),
            bad: rgb_tuple(rose),
            bad_ink: rgb(0xf4, 0xba, 0xd5),
            bad_soft: tint_dark(rose, 0.13),
            bad_row: tint_dark(rose, 0.06),
            info: rgb(0xa8, 0xb9, 0xf6),
            info_ink: rgb(0xb8, 0xc7, 0xf9),
            info_soft: tint_dark((0xa8, 0xb9, 0xf6), 0.15),

            chart_stops: [rgb_tuple(lilac), rgb_tuple(rose), rgb_tuple(peach)],
            aura_stops: [rgb_tuple(lilac), rgb_tuple(rose), rgb_tuple(peach)],
            rule_bar_colors: [
                rgb_tuple(lilac),
                rgb_tuple(sage),
                rgb_tuple(rose),
                rgb_tuple(peach),
                rgb(0xe0, 0x9c, 0xa8),
            ],
            preview_dots: [
                rgb_tuple(lilac),
                rgb_tuple(rose),
                rgb_tuple(peach),
                rgb_tuple(sage),
            ],
            shadow_base: crust,

            card_shadow: None,
        }
    }

    /// Selects a semantic rule-hit bar color based on policy name and row rank.
    #[must_use]
    pub fn rule_hit_bar_color(&self, policy: &str, muted: bool, row_idx: usize) -> Color {
        if !self.multi_pastel {
            return if muted {
                self.ink3.alpha(0.55)
            } else {
                self.accent_fill
            };
        }
        let upper = policy.to_ascii_uppercase();
        if muted || upper == "DIRECT" {
            self.rule_bar_colors[1]
        } else if upper.contains("REJECT") || upper.contains("BLOCK") {
            self.rule_bar_colors[4]
        } else if upper.contains("OPENAI") || upper.contains("AI") || upper.contains("CLAUDE") {
            self.rule_bar_colors[2]
        } else if policy.contains("流媒体") || upper.contains("MEDIA") || upper.contains("STREAM")
        {
            self.rule_bar_colors[3]
        } else {
            self.rule_bar_colors[row_idx % self.rule_bar_colors.len()]
        }
    }

    /// Neutral shadow tint matching the active theme's darkest ink/crust base.
    #[must_use]
    pub fn shadow_color(&self, alpha: f32) -> Color {
        rgba(
            self.shadow_base.0,
            self.shadow_base.1,
            self.shadow_base.2,
            alpha,
        )
    }

    #[must_use]
    pub fn app_badge_color(&self, app_name: &str) -> Color {
        if self.dark {
            match app_name.to_ascii_lowercase().as_str() {
                "chrome" => rgb_tuple(frappe::BLUE),
                "safari" => rgb_tuple(frappe::SAPPHIRE),
                "spotify" => rgb_tuple(frappe::GREEN),
                "telegram" => rgb_tuple(frappe::SKY),
                "code" => rgb_tuple(frappe::TEAL),
                "slack" => rgb_tuple(frappe::MAUVE),
                "discord" => rgb_tuple(frappe::LAVENDER),
                "music" => rgb_tuple(frappe::RED),
                "steam" => rgb_tuple(frappe::SUBTEXT1),
                _ => rgb_tuple(frappe::SUBTEXT0),
            }
        } else {
            match app_name.to_ascii_lowercase().as_str() {
                "chrome" => rgb_tuple(latte::BLUE),
                "safari" => rgb_tuple(latte::SAPPHIRE),
                "spotify" => rgb_tuple(latte::GREEN),
                "telegram" => rgb_tuple(latte::SKY),
                "code" => rgb_tuple(latte::TEAL),
                "slack" => rgb_tuple(latte::MAUVE),
                "discord" => rgb_tuple(latte::LAVENDER),
                "music" => rgb_tuple(latte::RED),
                "steam" => rgb_tuple(latte::SUBTEXT1),
                _ => rgb_tuple(latte::SUBTEXT0),
            }
        }
    }

    /// Selects the higher-contrast foreground (deep ink or white) for [`Self::app_badge_color`].
    #[must_use]
    pub fn app_badge_ink(&self, app_name: &str) -> Color {
        let bg = self.app_badge_color(app_name);
        let dark_ink = rgb(0x11, 0x11, 0x1b);
        if contrast_ratio(dark_ink, bg) >= contrast_ratio(Color::WHITE, bg) {
            dark_ink
        } else {
            Color::WHITE
        }
    }

    /// Theme accent caret color used by all text inputs.
    #[must_use]
    pub fn input_caret(&self) -> Color {
        self.accent
    }

    /// Translucent accent-family text selection highlight that stays clearly distinct from
    /// `field_bg` while keeping selected `ink` text WCAG AA readable across dark and light modes.
    #[must_use]
    pub fn input_selection(&self) -> Color {
        self.accent.alpha(if self.dark { 0.32 } else { 0.28 })
    }
}

#[must_use]
pub const fn sans(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

#[must_use]
pub const fn mono(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
        .family(Family::SystemMono)
        .features("'tnum' 1")
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_BADGE_SAMPLES: &[&str] = &[
        "chrome", "safari", "spotify", "telegram", "code", "slack", "discord", "music", "steam",
        "unknown",
    ];

    /// sRGB-space alpha composite `fg` over opaque `bg`, matching Rune's default `srgb_blend = true`
    /// (`Color::premul_srgb` + source-over onto a non-sRGB framebuffer).
    fn composite_over(fg: Color, bg: Color) -> Color {
        let a = fg.a.clamp(0.0, 1.0);
        let blend = |f: f32, b: f32| {
            let out_srgb = linear_to_srgb(f) * a + linear_to_srgb(b) * (1.0 - a);
            srgb_to_linear(out_srgb)
        };
        Color {
            r: blend(fg.r, bg.r),
            g: blend(fg.g, bg.g),
            b: blend(fg.b, bg.b),
            a: 1.0,
        }
    }

    fn to_srgb_u8(c: Color) -> (u8, u8, u8) {
        let ch = |v: f32| (linear_to_srgb(v) * 255.0).round().clamp(0.0, 255.0) as u8;
        (ch(c.r), ch(c.g), ch(c.b))
    }

    fn max_srgb_channel_delta(a: Color, b: Color) -> u8 {
        let (ar, ag, ab) = to_srgb_u8(a);
        let (br, bg, bb) = to_srgb_u8(b);
        ar.abs_diff(br).max(ag.abs_diff(bg)).max(ab.abs_diff(bb))
    }

    fn assert_contrast(label: &str, fg: Color, bg: Color, min_ratio: f32) {
        let ratio = contrast_ratio(fg, bg);
        assert!(
            ratio >= min_ratio,
            "{label}: WCAG 2.1 contrast {ratio:.2}:1 is below {min_ratio:.2}:1"
        );
    }

    #[test]
    fn srgb_alpha_composite_matches_rune_default_srgb_blend() {
        let check_blend = |label: &str, fg: Color, bg: Color| {
            let comp = composite_over(fg, bg);
            let top = fg.premul_srgb(1.0);
            let bot = bg.premul_srgb(1.0);
            let k = 1.0 - top[3];
            let rune_srgb = [
                top[0] + bot[0] * k,
                top[1] + bot[1] * k,
                top[2] + bot[2] * k,
            ];
            let actual_srgb = [
                linear_to_srgb(comp.r),
                linear_to_srgb(comp.g),
                linear_to_srgb(comp.b),
            ];
            for ch in 0..3 {
                assert!(
                    (actual_srgb[ch] - rune_srgb[ch]).abs() < 1e-5,
                    "{label} channel {ch}: composite_over {:.6} != Rune premul_srgb over {:.6}",
                    actual_srgb[ch],
                    rune_srgb[ch]
                );
            }
        };

        let dark = Palette::dark();
        let light = Palette::light();

        for css_alpha in [0.04, 0.08, 0.09, 0.13, 0.20] {
            check_blend(
                "frappe overlay@base",
                white_on_dark(css_alpha),
                dark.card_top,
            );
            check_blend(
                "frappe overlay@crust",
                white_on_dark(css_alpha),
                dark.side_bot,
            );
        }
        for css_alpha in [0.035, 0.05, 0.08, 0.13, 0.20] {
            check_blend("latte overlay@base", black_on_light(css_alpha), light.win);
            check_blend(
                "latte overlay@mantle",
                black_on_light(css_alpha),
                light.side_bot,
            );
        }
        check_blend("latte bad_soft@card_top", light.bad_soft, light.card_top);
        check_blend("frappe accent_soft@win", dark.accent_soft, dark.win);
        check_blend(
            "frappe accent_soft@pop_tile",
            dark.accent_soft,
            dark.pop_tile,
        );
        check_blend("frappe bad_soft@pop_tile", dark.bad_soft, dark.pop_tile);

        // Lock exact 8-bit GPU pixel RGB values for key sidebar/drawer/error/menubar composites.
        assert_eq!(
            to_srgb_u8(composite_over(dark.nav_active, dark.side_bot)),
            (50, 53, 69)
        );
        assert_eq!(
            to_srgb_u8(composite_over(dark.accent_soft, dark.pop_tile)),
            (79, 78, 103)
        );
        assert_eq!(
            to_srgb_u8(composite_over(dark.bad_soft, dark.pop_tile)),
            (80, 74, 93)
        );
        assert_eq!(
            to_srgb_u8(composite_over(light.nav_active, light.side_bot)),
            (218, 221, 228)
        );
        assert_eq!(
            to_srgb_u8(composite_over(light.tag_bg, light.pop)),
            (231, 233, 238)
        );
        assert_eq!(
            to_srgb_u8(composite_over(
                light.bad_soft,
                composite_over(light.bad_row, light.card_top)
            )),
            (249, 222, 228)
        );
    }

    fn assert_full_palette_wcag_aa(theme_name: &str, p: Palette) {
        let nav_on_side = composite_over(p.nav_active, p.side_bot);
        let nav_on_card_top = composite_over(p.nav_active, p.card_top);
        let nav_on_card_bot = composite_over(p.nav_active, p.card_bot);
        let bad_row_top = composite_over(p.bad_row, p.card_top);
        let bad_row_bot = composite_over(p.bad_row, p.card_bot);
        let tag_on_card_top = composite_over(p.tag_bg, p.card_top);
        let tag_on_card_bot = composite_over(p.tag_bg, p.card_bot);
        let tag_on_pop = composite_over(p.tag_bg, p.pop);
        let chip_on_win = composite_over(p.chip_bg, p.win);
        let selected_node_top = composite_over(p.accent_soft, p.win);
        let selected_on_card_top = composite_over(p.accent_soft, p.card_top);
        let selected_on_pop = composite_over(p.accent_soft, p.pop);
        let tag_on_selected_node = composite_over(p.tag_bg, selected_node_top);

        let surfaces = [
            ("win", p.win),
            ("card_top", p.card_top),
            ("card_bot", p.card_bot),
            ("side_top", p.side_top),
            ("side_bot", p.side_bot),
            ("nav_active@side_bot", nav_on_side),
            ("nav_active@card_top", nav_on_card_top),
            ("nav_active@card_bot", nav_on_card_bot),
            ("pop", p.pop),
            ("pop_tile", p.pop_tile),
            ("field_bg", p.field_bg),
            ("bad_row@card_top", bad_row_top),
            ("bad_row@card_bot", bad_row_bot),
            ("tag_bg@card_top", tag_on_card_top),
            ("tag_bg@card_bot", tag_on_card_bot),
            ("tag_bg@pop", tag_on_pop),
            ("tag_bg@selected_node", tag_on_selected_node),
            ("chip_bg@win", chip_on_win),
            ("selected_node@win", selected_node_top),
            ("accent_soft@card_top", selected_on_card_top),
            ("accent_soft@pop", selected_on_pop),
        ];

        for (ink_label, fg) in [("ink", p.ink), ("ink2", p.ink2), ("ink3", p.ink3)] {
            for (surf, bg) in surfaces {
                assert_contrast(&format!("{theme_name} {ink_label} on {surf}"), fg, bg, 4.5);
            }
        }

        assert_contrast(
            &format!("{theme_name} accent_ink on accent_fill"),
            p.accent_ink,
            p.accent_fill,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_ink on accent_2"),
            p.accent_ink,
            p.accent_2,
            4.5,
        );
        assert_contrast(&format!("{theme_name} accent on win"), p.accent, p.win, 4.5);
        assert_contrast(
            &format!("{theme_name} accent on card_top"),
            p.accent,
            p.card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent on card_bot"),
            p.accent,
            p.card_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_text on accent_soft@card_top"),
            p.accent_text,
            composite_over(p.accent_soft, p.card_top),
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_text on accent_soft@card_bot"),
            p.accent_text,
            composite_over(p.accent_soft, p.card_bot),
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_text on accent_soft@win"),
            p.accent_text,
            selected_node_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_text on accent_soft@side_bot"),
            p.accent_text,
            composite_over(p.accent_soft, p.side_bot),
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_text on accent_soft@pop_tile"),
            p.accent_text,
            composite_over(p.accent_soft, p.pop_tile),
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_text on accent_soft@pop"),
            p.accent_text,
            selected_on_pop,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} accent_text on pop"),
            p.accent_text,
            p.pop,
            4.5,
        );

        let good_on_card_top = composite_over(p.good_soft, p.card_top);
        let good_on_card_bot = composite_over(p.good_soft, p.card_bot);
        let good_on_pop = composite_over(p.good_soft, p.pop);
        let good_on_pop_tile = composite_over(p.good_soft, p.pop_tile);
        assert_contrast(
            &format!("{theme_name} good_ink on good_soft@card_top"),
            p.good_ink,
            good_on_card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} good_ink on good_soft@card_bot"),
            p.good_ink,
            good_on_card_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} good_ink on good_soft@pop"),
            p.good_ink,
            good_on_pop,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} good_ink on good_soft@pop_tile"),
            p.good_ink,
            good_on_pop_tile,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} good_ink on card_top"),
            p.good_ink,
            p.card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} good_ink on selected_node@win"),
            p.good_ink,
            selected_node_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} good_ink on pop"),
            p.good_ink,
            p.pop,
            4.5,
        );

        let warn_on_card_top = composite_over(p.warn_soft, p.card_top);
        let warn_on_card_bot = composite_over(p.warn_soft, p.card_bot);
        let warn_on_pop = composite_over(p.warn_soft, p.pop);
        let warn_on_pop_tile = composite_over(p.warn_soft, p.pop_tile);
        let warn_on_side_bot = composite_over(p.warn_soft, p.side_bot);
        assert_contrast(
            &format!("{theme_name} warn_ink on warn_soft@card_top"),
            p.warn_ink,
            warn_on_card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on warn_soft@card_bot"),
            p.warn_ink,
            warn_on_card_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on warn_soft@pop"),
            p.warn_ink,
            warn_on_pop,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on warn_soft@pop_tile"),
            p.warn_ink,
            warn_on_pop_tile,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on warn_soft@side_bot"),
            p.warn_ink,
            warn_on_side_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on card_top"),
            p.warn_ink,
            p.card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on card_bot"),
            p.warn_ink,
            p.card_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on pop"),
            p.warn_ink,
            p.pop,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} warn_ink on pop_tile"),
            p.warn_ink,
            p.pop_tile,
            4.5,
        );

        let info_on_card_top = composite_over(p.info_soft, p.card_top);
        let info_on_card_bot = composite_over(p.info_soft, p.card_bot);
        assert_contrast(
            &format!("{theme_name} info_ink on info_soft@card_top"),
            p.info_ink,
            info_on_card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} info_ink on info_soft@card_bot"),
            p.info_ink,
            info_on_card_bot,
            4.5,
        );

        let bad_on_card_top = composite_over(p.bad_soft, p.card_top);
        let bad_on_card_bot = composite_over(p.bad_soft, p.card_bot);
        let bad_on_bad_row_top = composite_over(p.bad_soft, bad_row_top);
        let bad_on_bad_row_bot = composite_over(p.bad_soft, bad_row_bot);
        let bad_on_pop = composite_over(p.bad_soft, p.pop);
        let bad_on_pop_tile = composite_over(p.bad_soft, p.pop_tile);
        assert_contrast(
            &format!("{theme_name} bad_ink on win"),
            p.bad_ink,
            p.win,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on card_top"),
            p.bad_ink,
            p.card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on card_bot"),
            p.bad_ink,
            p.card_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on tag_bg@pop"),
            p.bad_ink,
            tag_on_pop,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on bad_soft@card_top"),
            p.bad_ink,
            bad_on_card_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on bad_soft@card_bot"),
            p.bad_ink,
            bad_on_card_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on bad_soft@bad_row@card_top"),
            p.bad_ink,
            bad_on_bad_row_top,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on bad_soft@bad_row@card_bot"),
            p.bad_ink,
            bad_on_bad_row_bot,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on bad_soft@pop"),
            p.bad_ink,
            bad_on_pop,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on bad_soft@pop_tile"),
            p.bad_ink,
            bad_on_pop_tile,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} bad_ink on selected_node@win"),
            p.bad_ink,
            selected_node_top,
            4.5,
        );

        // Graphical UI components, gradient controls, traffic curves, and rule bars (>= 3.0:1).
        for (gfx_label, fg) in [
            ("good", p.good),
            ("bad", p.bad),
            ("info", p.info),
            ("up", p.up),
            ("accent_fill", p.accent_fill),
            ("accent_grad_start", p.accent_grad_start),
            ("accent_grad_end", p.accent_grad_end),
        ] {
            assert_contrast(
                &format!("{theme_name} {gfx_label} graphical on card_top"),
                fg,
                p.card_top,
                3.0,
            );
        }
        for (grad_label, bg) in [
            ("accent_grad_start", p.accent_grad_start),
            ("accent_grad_end", p.accent_grad_end),
        ] {
            assert_contrast(
                &format!("{theme_name} accent_ink on {grad_label}"),
                p.accent_ink,
                bg,
                3.0,
            );
            assert_contrast(
                &format!("{theme_name} knob_on on {grad_label}"),
                p.knob_on,
                bg,
                3.0,
            );
        }
        for (idx, &stop) in p.chart_stops.iter().enumerate() {
            assert_contrast(
                &format!("{theme_name} chart_stops[{idx}] on card_top"),
                stop,
                p.card_top,
                3.0,
            );
        }
        if p.multi_pastel {
            for (idx, &bar) in p.rule_bar_colors.iter().enumerate() {
                assert_contrast(
                    &format!("{theme_name} rule_bar_colors[{idx}] on card_top"),
                    bar,
                    p.card_top,
                    3.0,
                );
            }
        }
        for app in APP_BADGE_SAMPLES {
            assert_contrast(
                &format!("{theme_name} app_badge_ink({app}) on app_badge_color({app})"),
                p.app_badge_ink(app),
                p.app_badge_color(app),
                4.5,
            );
        }

        assert_input_caret_and_selection(theme_name, p);
    }

    fn assert_input_caret_and_selection(theme_name: &str, p: Palette) {
        let caret = p.input_caret();
        let selection = p.input_selection();

        assert_eq!(
            caret, p.accent,
            "{theme_name} input_caret must match theme accent"
        );
        assert!(
            (caret.a - 1.0).abs() < 1e-5,
            "{theme_name} input_caret must stay opaque (got alpha={})",
            caret.a
        );
        assert_contrast(
            &format!("{theme_name} input_caret on field_bg"),
            caret,
            p.field_bg,
            4.5,
        );

        assert!(
            (selection.r - p.accent.r).abs() < 1e-5
                && (selection.g - p.accent.g).abs() < 1e-5
                && (selection.b - p.accent.b).abs() < 1e-5,
            "{theme_name} input_selection RGB must stay in the accent color family"
        );
        assert!(
            (0.20..=0.45).contains(&selection.a),
            "{theme_name} input_selection alpha {} must stay translucent yet distinct",
            selection.a
        );

        let sel_on_field = composite_over(selection, p.field_bg);
        assert_contrast(
            &format!("{theme_name} ink on input_selection@field_bg"),
            p.ink,
            sel_on_field,
            4.5,
        );
        assert_contrast(
            &format!("{theme_name} input_selection@field_bg vs field_bg"),
            sel_on_field,
            p.field_bg,
            1.45,
        );
        let delta = max_srgb_channel_delta(sel_on_field, p.field_bg);
        assert!(
            delta >= 40,
            "{theme_name} input_selection@field_bg max sRGB channel delta {delta} is below 40 (sel={:?}, field_bg={:?})",
            to_srgb_u8(sel_on_field),
            to_srgb_u8(p.field_bg)
        );
    }

    #[test]
    fn all_eight_theme_palettes_have_visible_input_caret_and_selection() {
        for preset in ColorTheme::ALL {
            for dark in [true, false] {
                let mode = if dark { "dark" } else { "light" };
                let label = format!("{}-{mode}", preset.slug());
                assert_input_caret_and_selection(&label, Palette::resolve(preset, dark));
            }
        }
    }

    #[test]
    fn all_eight_theme_palettes_meet_wcag_aa_contrast() {
        for preset in ColorTheme::ALL {
            for dark in [true, false] {
                let mode = if dark { "dark" } else { "light" };
                let label = format!("{}-{mode}", preset.slug());
                let p = Palette::resolve(preset, dark);
                assert_eq!(p.dark, dark);
                assert_eq!(p.multi_pastel, preset != ColorTheme::Catppuccin);
                assert_full_palette_wcag_aa(&label, p);
            }
        }
    }

    #[test]
    fn frappe_dark_palette_meets_wcag_aa_contrast_and_uses_official_tokens() {
        let p = Palette::dark();

        assert_eq!(p.card_top, rgb(0x30, 0x34, 0x46));
        assert_eq!(p.win, rgb(0x29, 0x2c, 0x3c));
        assert_eq!(p.side_top, rgb(0x23, 0x26, 0x34));
        assert_eq!(p.accent, rgb(0xca, 0x9e, 0xe6));
        assert_eq!(p.accent_fill, rgb(0xca, 0x9e, 0xe6));
        assert_eq!(p.accent_ink, rgb(0x23, 0x26, 0x34));
        assert_eq!(p.good, rgb(0xa6, 0xd1, 0x89));
        assert_eq!(p.bad, rgb(0xe7, 0x82, 0x84));
        assert_eq!(p.info, rgb(0x8c, 0xaa, 0xee));

        assert_full_palette_wcag_aa("frappe", p);

        for (sem, fg) in [
            ("good", p.good),
            ("good_ink", p.good_ink),
            ("warn", p.warn),
            ("warn_ink", p.warn_ink),
            ("bad", p.bad),
            ("bad_ink", p.bad_ink),
            ("info", p.info),
            ("info_ink", p.info_ink),
        ] {
            assert_contrast(&format!("frappe {sem} on card_top"), fg, p.card_top, 4.5);
            assert_contrast(&format!("frappe {sem} on win"), fg, p.win, 4.5);
        }
    }

    #[test]
    fn latte_light_palette_meets_wcag_contrast_and_uses_official_tokens() {
        let p = Palette::light();

        assert_eq!(p.win, rgb(0xef, 0xf1, 0xf5));
        assert_eq!(p.side_top, rgb(0xe6, 0xe9, 0xef));
        assert_eq!(p.side_bot, rgb(0xe6, 0xe9, 0xef));
        assert_eq!(p.accent, rgb(0x88, 0x39, 0xef));
        assert_eq!(p.accent_fill, rgb(0x88, 0x39, 0xef));
        assert_eq!(p.good, rgb(0x40, 0xa0, 0x2b));
        assert_eq!(p.warn, rgb(0xdf, 0x8e, 0x1d));
        assert_eq!(p.bad, rgb(0xd2, 0x0f, 0x39));
        assert_eq!(p.info, rgb(0x1e, 0x66, 0xf5));

        assert_full_palette_wcag_aa("latte", p);

        // Official Catppuccin Latte Green (#40a02b) remains verbatim for graphical dots/bars (>= 3.0:1 on cards).
        assert_contrast("latte good graphical on card_top", p.good, p.card_top, 3.0);

        let shadow = p.card_shadow.expect("latte card shadow present");
        // Verify neutral Catppuccin Text shadow rather than warm brown (r <= b in cool neutral tint).
        assert!(
            shadow.color.b >= shadow.color.r,
            "latte card shadow should stay cool/neutral Catppuccin Text-tinted"
        );
    }

    #[test]
    fn semantic_motion_springs_are_critically_damped_and_crisp() {
        for (name, spring) in [
            ("CONTROL", motion::CONTROL),
            ("INDICATOR", motion::INDICATOR),
            ("SURFACE", motion::SURFACE),
        ] {
            assert_eq!(
                spring.bounce, 0.0,
                "{name} spring must be critically damped (zero overshoot)"
            );
            assert!(
                (spring.zeta() - 1.0).abs() < 1e-5,
                "{name} spring damping ratio zeta={} must equal 1.0",
                spring.zeta()
            );
            assert!(
                spring.duration > 0.10 && spring.duration <= 0.35,
                "{name} spring duration={}s should remain crisp for desktop controls",
                spring.duration
            );
        }
    }
}
