//! Precision-instrument dark and light design tokens matching `index.html` and `menubar.html`.

use rune::{Color, Family, Shadow, TextStyle};

pub const SIDEBAR_WIDTH: f32 = 224.0;
pub const TOOLBAR_HEIGHT: f32 = 52.0;
pub const DRAWER_WIDTH: f32 = 360.0;
pub const FLYOUT_WIDTH: f32 = 340.0;

pub const R_SM: f32 = 6.0;
pub const R_MD: f32 = 10.0;
pub const R_LG: f32 = 14.0;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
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
    pub accent_ink: Color,
    pub accent_soft: Color,
    pub accent_line: Color,

    pub up: Color,
    pub up_ink: Color,
    pub good: Color,
    pub good_soft: Color,
    pub warn: Color,
    pub warn_soft: Color,
    pub bad: Color,
    pub bad_soft: Color,
    pub bad_row: Color,
    pub info: Color,
    pub info_soft: Color,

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

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: srgb_u8_to_linear(r),
        g: srgb_u8_to_linear(g),
        b: srgb_u8_to_linear(b),
        a: 1.0,
    }
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: srgb_u8_to_linear(r),
        g: srgb_u8_to_linear(g),
        b: srgb_u8_to_linear(b),
        a,
    }
}

/// Converts a CSS sRGB white overlay alpha over a dark surface (`#121317`, sRGB ~0.07)
/// into the equivalent linear-light alpha so Rune renders the same perceptual contrast.
fn white_on_dark(css_alpha: f32) -> Color {
    let bg_srgb = 0.068_f32;
    let out_srgb = bg_srgb + css_alpha * (1.0 - bg_srgb);
    let bg_lin = srgb_to_linear(bg_srgb);
    let out_lin = srgb_to_linear(out_srgb);
    let lin_alpha = ((out_lin - bg_lin) / (1.0 - bg_lin)).clamp(0.0, 1.0);
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: lin_alpha,
    }
}

/// Converts a CSS sRGB black overlay alpha over a light surface (`#f9f8f5`, sRGB ~0.97)
/// into the equivalent linear-light alpha.
fn black_on_light(css_alpha: f32) -> Color {
    let bg_srgb = 0.97_f32;
    let out_srgb = bg_srgb * (1.0 - css_alpha);
    let bg_lin = srgb_to_linear(bg_srgb);
    let out_lin = srgb_to_linear(out_srgb);
    let lin_alpha = ((bg_lin - out_lin) / bg_lin).clamp(0.0, 1.0);
    Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: lin_alpha,
    }
}

/// Converts a CSS sRGB colored soft-tint alpha over dark obsidian to linear-light alpha.
fn tint_dark(r: u8, g: u8, b: u8, css_alpha: f32) -> Color {
    rgba(r, g, b, (css_alpha * 0.62).clamp(0.0, 1.0))
}

/// Converts a CSS sRGB colored soft-tint alpha over light porcelain to linear-light alpha.
fn tint_light(r: u8, g: u8, b: u8, css_alpha: f32) -> Color {
    rgba(r, g, b, (css_alpha * 1.35).clamp(0.0, 1.0))
}

impl Palette {
    #[must_use]
    pub fn of(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    #[must_use]
    pub fn dark() -> Self {
        Self {
            dark: true,
            win: rgb(0x0e, 0x0f, 0x12),
            side_top: rgb(0x14, 0x15, 0x1a),
            side_bot: rgb(0x11, 0x12, 0x16),
            card_top: rgb(0x15, 0x16, 0x1b),
            card_bot: rgb(0x11, 0x12, 0x16),
            card_hover: rgb(0x1a, 0x1b, 0x21),
            pop: rgb(0x16, 0x17, 0x1b),
            pop_tile: rgb(0x1e, 0x1f, 0x24),
            pop_tile_hover: rgb(0x24, 0x26, 0x2c),
            field_bg: rgb(0x0b, 0x0c, 0x0f),
            seg_bg: white_on_dark(0.05),
            seg_on: rgb(0x22, 0x24, 0x2a),
            switch_off: white_on_dark(0.14),
            knob: rgb(0xd8, 0xd5, 0xcf),
            knob_on: rgb(0xff, 0xfa, 0xf1),
            hl: white_on_dark(0.04),
            line: white_on_dark(0.07),
            line2: white_on_dark(0.11),
            line3: white_on_dark(0.17),
            dashed_line: Color::WHITE.alpha(0.095),
            field_line: Color::WHITE.alpha(0.095),
            step_line: Color::WHITE.alpha(0.15),
            nav_hover: white_on_dark(0.045),
            nav_active: white_on_dark(0.08),
            row_hover: white_on_dark(0.035),
            chip_bg: white_on_dark(0.085),
            tag_bg: white_on_dark(0.065),
            bar_track: white_on_dark(0.08),

            ink: rgb(0xee, 0xeb, 0xe5),
            ink2: rgb(0xa3, 0xa0, 0x9a),
            ink3: rgb(0x6c, 0x6a, 0x66),

            accent: rgb(0xe3, 0xbb, 0x7d),
            accent_fill: rgb(0xe3, 0xbb, 0x7d),
            accent_2: rgb(0xf1, 0xd3, 0xa2),
            accent_ink: rgb(0x1d, 0x15, 0x09),
            accent_soft: tint_dark(227, 187, 125, 0.13),
            accent_line: rgba(227, 187, 125, 0.36),

            up: rgb(0x93, 0xa9, 0xc9),
            up_ink: rgb(0xd9, 0xdf, 0xe8),
            good: rgb(0x86, 0xd1, 0xa4),
            good_soft: tint_dark(134, 209, 164, 0.12),
            warn: rgb(0xe5, 0xc3, 0x6d),
            warn_soft: tint_dark(229, 195, 109, 0.12),
            bad: rgb(0xec, 0x85, 0x76),
            bad_soft: tint_dark(236, 133, 118, 0.12),
            bad_row: tint_dark(236, 133, 118, 0.06),
            info: rgb(0x93, 0xa9, 0xc9),
            info_soft: tint_dark(147, 169, 201, 0.13),

            card_shadow: None,
        }
    }

    #[must_use]
    pub fn light() -> Self {
        Self {
            dark: false,
            win: rgb(0xf7, 0xf6, 0xf3),
            side_top: rgb(0xef, 0xed, 0xe8),
            side_bot: rgb(0xeb, 0xe9, 0xe4),
            card_top: rgb(0xff, 0xff, 0xff),
            card_bot: rgb(0xfd, 0xfc, 0xfa),
            card_hover: rgb(0xfa, 0xf9, 0xf6),
            pop: rgb(0xff, 0xff, 0xff),
            pop_tile: rgb(0xfa, 0xf9, 0xf7),
            pop_tile_hover: rgb(0xff, 0xff, 0xff),
            field_bg: rgb(0xff, 0xff, 0xff),
            seg_bg: black_on_light(0.045),
            seg_on: rgb(0xff, 0xff, 0xff),
            switch_off: black_on_light(0.14),
            knob: rgb(0xff, 0xff, 0xff),
            knob_on: rgb(0xff, 0xfa, 0xf1),
            hl: rgba(255, 255, 255, 0.9),
            line: black_on_light(0.065),
            line2: black_on_light(0.095),
            line3: black_on_light(0.16),
            dashed_line: Color::BLACK.alpha(0.105),
            field_line: Color::BLACK.alpha(0.12),
            step_line: Color::BLACK.alpha(0.17),
            nav_hover: black_on_light(0.035),
            nav_active: black_on_light(0.065),
            row_hover: black_on_light(0.025),
            chip_bg: black_on_light(0.06),
            tag_bg: black_on_light(0.05),
            bar_track: black_on_light(0.06),

            ink: rgb(0x1c, 0x1b, 0x19),
            ink2: rgb(0x5d, 0x5a, 0x55),
            ink3: rgb(0x8c, 0x88, 0x82),

            accent: rgb(0x94, 0x65, 0x1f),
            accent_fill: rgb(0xcf, 0x9f, 0x55),
            accent_2: rgb(0xdc, 0xb0, 0x6a),
            accent_ink: rgb(0x22, 0x17, 0x07),
            accent_soft: tint_light(207, 159, 85, 0.13),
            accent_line: rgba(170, 118, 44, 0.42),

            up: rgb(0x5f, 0x7e, 0xa8),
            up_ink: rgb(0x2f, 0x40, 0x5a),
            good: rgb(0x2b, 0x8a, 0x55),
            good_soft: tint_light(43, 138, 85, 0.10),
            warn: rgb(0xa8, 0x7a, 0x12),
            warn_soft: tint_light(168, 122, 18, 0.11),
            bad: rgb(0xc8, 0x4a, 0x36),
            bad_soft: tint_light(200, 74, 54, 0.09),
            bad_row: tint_light(200, 74, 54, 0.045),
            info: rgb(0x4f, 0x6f, 0x9a),
            info_soft: tint_light(79, 111, 154, 0.10),

            card_shadow: Some(Shadow {
                x: 0.0,
                y: 2.0,
                blur: 8.0,
                spread: -3.0,
                color: rgba(40, 30, 10, 0.12),
                inset: false,
            }),
        }
    }

    #[must_use]
    pub fn brand_top(&self) -> Color {
        rgb(0xf3, 0xd6, 0xa6)
    }

    #[must_use]
    pub fn brand_bot(&self) -> Color {
        rgb(0xb5, 0x85, 0x3f)
    }

    #[must_use]
    pub fn brand_stroke(&self) -> Color {
        rgb(0x2a, 0x1d, 0x0a)
    }

    #[must_use]
    pub fn app_badge_color(&self, app_name: &str) -> Color {
        match app_name.to_ascii_lowercase().as_str() {
            "chrome" => rgb(0x42, 0x85, 0xf4),
            "safari" => rgb(0x3a, 0x9b, 0xee),
            "spotify" => rgb(0x2d, 0xbd, 0x62),
            "telegram" => rgb(0x37, 0xa8, 0xe8),
            "code" => rgb(0x32, 0x7d, 0xc8),
            "slack" => rgb(0x7d, 0x52, 0xa6),
            "discord" => rgb(0x63, 0x6e, 0xe5),
            "music" => rgb(0xd9, 0x45, 0x5f),
            "steam" => rgb(0x4f, 0x65, 0x84),
            _ => rgb(0x52, 0x57, 0x63),
        }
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
