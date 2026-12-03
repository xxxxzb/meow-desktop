//! Catppuccin Mocha (dark) and Latte (light) design tokens with Mauve as the primary accent.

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

/// Official Catppuccin Mocha 26-color palette (sRGB bytes).
#[allow(dead_code)]
mod mocha {
    pub const CRUST: (u8, u8, u8) = (0x11, 0x11, 0x1b);
    pub const MANTLE: (u8, u8, u8) = (0x18, 0x18, 0x25);
    pub const BASE: (u8, u8, u8) = (0x1e, 0x1e, 0x2e);
    pub const SURFACE0: (u8, u8, u8) = (0x31, 0x32, 0x44);
    pub const SURFACE1: (u8, u8, u8) = (0x45, 0x47, 0x5a);
    pub const SURFACE2: (u8, u8, u8) = (0x58, 0x5b, 0x70);
    pub const OVERLAY0: (u8, u8, u8) = (0x6c, 0x70, 0x86);
    pub const OVERLAY1: (u8, u8, u8) = (0x7f, 0x84, 0x9c);
    pub const OVERLAY2: (u8, u8, u8) = (0x93, 0x99, 0xb2);
    pub const SUBTEXT0: (u8, u8, u8) = (0xa6, 0xad, 0xc8);
    pub const SUBTEXT1: (u8, u8, u8) = (0xba, 0xc2, 0xde);
    pub const TEXT: (u8, u8, u8) = (0xcd, 0xd6, 0xf4);
    pub const MAUVE: (u8, u8, u8) = (0xcb, 0xa6, 0xf7);
    pub const LAVENDER: (u8, u8, u8) = (0xb4, 0xbe, 0xfe);
    pub const BLUE: (u8, u8, u8) = (0x89, 0xb4, 0xfa);
    pub const SAPPHIRE: (u8, u8, u8) = (0x74, 0xc7, 0xec);
    pub const SKY: (u8, u8, u8) = (0x89, 0xdc, 0xeb);
    pub const TEAL: (u8, u8, u8) = (0x94, 0xe2, 0xd5);
    pub const GREEN: (u8, u8, u8) = (0xa6, 0xe3, 0xa1);
    pub const YELLOW: (u8, u8, u8) = (0xf9, 0xe2, 0xaf);
    pub const PEACH: (u8, u8, u8) = (0xfa, 0xb3, 0x87);
    pub const MAROON: (u8, u8, u8) = (0xeb, 0xa0, 0xac);
    pub const RED: (u8, u8, u8) = (0xf3, 0x8b, 0xa8);
    pub const PINK: (u8, u8, u8) = (0xf5, 0xc2, 0xe7);
    pub const FLAMINGO: (u8, u8, u8) = (0xf2, 0xcd, 0xcd);
    pub const ROSEWATER: (u8, u8, u8) = (0xf5, 0xe0, 0xdc);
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

#[cfg(test)]
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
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

/// Neutral translucent Mocha Text (`#cdd6f4`) overlay for Rune's default `srgb_blend = true`.
fn white_on_dark(css_alpha: f32) -> Color {
    rgba(
        mocha::TEXT.0,
        mocha::TEXT.1,
        mocha::TEXT.2,
        css_alpha.clamp(0.0, 1.0),
    )
}

/// Neutral translucent Latte Text (`#4c4f69`) overlay for Rune's default `srgb_blend = true`.
fn black_on_light(css_alpha: f32) -> Color {
    rgba(
        latte::TEXT.0,
        latte::TEXT.1,
        latte::TEXT.2,
        css_alpha.clamp(0.0, 1.0),
    )
}

/// Colored soft-tint overlay for Mocha dark surfaces under Rune's default `srgb_blend = true`.
fn tint_dark((r, g, b): (u8, u8, u8), css_alpha: f32) -> Color {
    rgba(r, g, b, css_alpha.clamp(0.0, 1.0))
}

/// Colored soft-tint overlay for Latte light surfaces under Rune's default `srgb_blend = true`.
fn tint_light((r, g, b): (u8, u8, u8), css_alpha: f32) -> Color {
    rgba(r, g, b, css_alpha.clamp(0.0, 1.0))
}

impl Palette {
    #[must_use]
    pub fn of(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    /// Catppuccin Mocha (dark) palette with Mauve (`#cba6f7`) primary accent.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            dark: true,
            win: rgb_tuple(mocha::MANTLE),
            side_top: rgb_tuple(mocha::CRUST),
            side_bot: rgb_tuple(mocha::CRUST),
            card_top: rgb_tuple(mocha::BASE),
            card_bot: rgb_tuple(mocha::BASE),
            card_hover: rgb_tuple(mocha::SURFACE0),
            pop: rgb_tuple(mocha::BASE),
            pop_tile: rgb_tuple(mocha::SURFACE0),
            pop_tile_hover: rgb_tuple(mocha::SURFACE1),
            field_bg: rgb_tuple(mocha::CRUST),
            seg_bg: white_on_dark(0.05),
            seg_on: rgb_tuple(mocha::SURFACE0),
            switch_off: rgb_tuple(mocha::SURFACE1),
            knob: rgb_tuple(mocha::SUBTEXT1),
            knob_on: rgb_tuple(mocha::CRUST),
            hl: white_on_dark(0.04),
            line: white_on_dark(0.08),
            line2: white_on_dark(0.13),
            line3: white_on_dark(0.20),
            dashed_line: rgba(
                mocha::OVERLAY0.0,
                mocha::OVERLAY0.1,
                mocha::OVERLAY0.2,
                0.32,
            ),
            field_line: rgba(
                mocha::SURFACE2.0,
                mocha::SURFACE2.1,
                mocha::SURFACE2.2,
                0.55,
            ),
            step_line: rgba(
                mocha::OVERLAY0.0,
                mocha::OVERLAY0.1,
                mocha::OVERLAY0.2,
                0.45,
            ),
            nav_hover: white_on_dark(0.05),
            nav_active: white_on_dark(0.09),
            row_hover: white_on_dark(0.04),
            chip_bg: white_on_dark(0.09),
            tag_bg: white_on_dark(0.065),
            bar_track: white_on_dark(0.09),

            ink: rgb_tuple(mocha::TEXT),
            ink2: rgb_tuple(mocha::SUBTEXT1),
            ink3: rgb_tuple(mocha::SUBTEXT0),

            accent: rgb_tuple(mocha::MAUVE),
            accent_fill: rgb_tuple(mocha::MAUVE),
            accent_2: rgb_tuple(mocha::LAVENDER),
            accent_text: rgb_tuple(mocha::MAUVE),
            accent_ink: rgb_tuple(mocha::CRUST),
            accent_soft: tint_dark(mocha::MAUVE, 0.12),
            accent_line: rgba(mocha::MAUVE.0, mocha::MAUVE.1, mocha::MAUVE.2, 0.42),

            up: rgb_tuple(mocha::SAPPHIRE),
            up_ink: rgb_tuple(mocha::SUBTEXT1),
            good: rgb_tuple(mocha::GREEN),
            good_ink: rgb_tuple(mocha::GREEN),
            good_soft: tint_dark(mocha::GREEN, 0.14),
            warn: rgb_tuple(mocha::YELLOW),
            warn_ink: rgb_tuple(mocha::YELLOW),
            warn_soft: tint_dark(mocha::YELLOW, 0.14),
            bad: rgb_tuple(mocha::RED),
            bad_ink: rgb_tuple(mocha::RED),
            bad_soft: tint_dark(mocha::RED, 0.09),
            bad_row: tint_dark(mocha::RED, 0.06),
            info: rgb_tuple(mocha::BLUE),
            info_ink: rgb_tuple(mocha::BLUE),
            info_soft: tint_dark(mocha::BLUE, 0.15),

            card_shadow: None,
        }
    }

    /// Catppuccin Latte (light) palette with Mauve (`#8839ef`) primary accent.
    #[must_use]
    pub fn light() -> Self {
        Self {
            dark: false,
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
            dashed_line: rgba(
                latte::SURFACE2.0,
                latte::SURFACE2.1,
                latte::SURFACE2.2,
                0.50,
            ),
            field_line: rgba(
                latte::SURFACE1.0,
                latte::SURFACE1.1,
                latte::SURFACE1.2,
                0.85,
            ),
            step_line: rgba(
                latte::OVERLAY0.0,
                latte::OVERLAY0.1,
                latte::OVERLAY0.2,
                0.55,
            ),
            nav_hover: black_on_light(0.045),
            nav_active: black_on_light(0.08),
            row_hover: black_on_light(0.035),
            chip_bg: black_on_light(0.075),
            tag_bg: black_on_light(0.05),
            bar_track: black_on_light(0.075),

            ink: rgb_tuple(latte::TEXT),
            ink2: rgb_tuple(latte::SUBTEXT1),
            ink3: rgb_tuple(latte::SUBTEXT1),

            accent: rgb_tuple(latte::MAUVE),
            accent_fill: rgb_tuple(latte::MAUVE),
            accent_2: rgb(0x74, 0x29, 0xdc),
            accent_text: rgb(0x74, 0x29, 0xdc),
            accent_ink: rgb(0xff, 0xff, 0xff),
            accent_soft: tint_light(latte::MAUVE, 0.09),
            accent_line: rgba(latte::MAUVE.0, latte::MAUVE.1, latte::MAUVE.2, 0.38),

            up: rgb_tuple(latte::SAPPHIRE),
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

            card_shadow: Some(Shadow {
                x: 0.0,
                y: 2.0,
                blur: 8.0,
                spread: -3.0,
                color: rgba(latte::TEXT.0, latte::TEXT.1, latte::TEXT.2, 0.12),
                inset: false,
            }),
        }
    }

    /// Neutral shadow tint matching Catppuccin Crust (Mocha) or Text (Latte).
    #[must_use]
    pub fn shadow_color(&self, alpha: f32) -> Color {
        if self.dark {
            rgba(mocha::CRUST.0, mocha::CRUST.1, mocha::CRUST.2, alpha)
        } else {
            rgba(latte::TEXT.0, latte::TEXT.1, latte::TEXT.2, alpha)
        }
    }

    #[must_use]
    pub fn brand_top(&self) -> Color {
        rgb_tuple(mocha::LAVENDER)
    }

    #[must_use]
    pub fn brand_bot(&self) -> Color {
        rgb_tuple(mocha::MAUVE)
    }

    #[must_use]
    pub fn brand_stroke(&self) -> Color {
        rgb_tuple(mocha::CRUST)
    }

    #[must_use]
    pub fn app_badge_color(&self, app_name: &str) -> Color {
        if self.dark {
            match app_name.to_ascii_lowercase().as_str() {
                "chrome" => rgb_tuple(mocha::BLUE),
                "safari" => rgb_tuple(mocha::SAPPHIRE),
                "spotify" => rgb_tuple(mocha::GREEN),
                "telegram" => rgb_tuple(mocha::SKY),
                "code" => rgb_tuple(mocha::TEAL),
                "slack" => rgb_tuple(mocha::MAUVE),
                "discord" => rgb_tuple(mocha::LAVENDER),
                "music" => rgb_tuple(mocha::RED),
                "steam" => rgb_tuple(mocha::SUBTEXT1),
                _ => rgb_tuple(mocha::SUBTEXT0),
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

    /// Selects the higher-contrast foreground (`mocha::CRUST` or white) for [`Self::app_badge_color`].
    #[must_use]
    pub fn app_badge_ink(&self, app_name: &str) -> Color {
        let bg = self.app_badge_color(app_name);
        let dark_ink = rgb_tuple(mocha::CRUST);
        if contrast_ratio(dark_ink, bg) >= contrast_ratio(Color::WHITE, bg) {
            dark_ink
        } else {
            Color::WHITE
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
                "mocha overlay@base",
                white_on_dark(css_alpha),
                dark.card_top,
            );
            check_blend(
                "mocha overlay@crust",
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
        check_blend("mocha accent_soft@win", dark.accent_soft, dark.win);
        check_blend(
            "mocha accent_soft@pop_tile",
            dark.accent_soft,
            dark.pop_tile,
        );
        check_blend("mocha bad_soft@pop_tile", dark.bad_soft, dark.pop_tile);

        // Lock exact 8-bit GPU pixel RGB values for key sidebar/drawer/error/menubar composites.
        assert_eq!(
            to_srgb_u8(composite_over(dark.nav_active, dark.side_bot)),
            (34, 35, 47)
        );
        assert_eq!(
            to_srgb_u8(composite_over(dark.accent_soft, dark.pop_tile)),
            (67, 64, 89)
        );
        assert_eq!(
            to_srgb_u8(composite_over(dark.bad_soft, dark.pop_tile)),
            (66, 58, 77)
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

        for app in APP_BADGE_SAMPLES {
            assert_contrast(
                &format!("{theme_name} app_badge_ink({app}) on app_badge_color({app})"),
                p.app_badge_ink(app),
                p.app_badge_color(app),
                4.5,
            );
        }
    }

    #[test]
    fn mocha_dark_palette_meets_wcag_aa_contrast_and_uses_official_tokens() {
        let p = Palette::dark();

        assert_eq!(p.card_top, rgb(0x1e, 0x1e, 0x2e));
        assert_eq!(p.win, rgb(0x18, 0x18, 0x25));
        assert_eq!(p.side_top, rgb(0x11, 0x11, 0x1b));
        assert_eq!(p.accent, rgb(0xcb, 0xa6, 0xf7));
        assert_eq!(p.accent_fill, rgb(0xcb, 0xa6, 0xf7));
        assert_eq!(p.accent_ink, rgb(0x11, 0x11, 0x1b));
        assert_eq!(p.good, rgb(0xa6, 0xe3, 0xa1));
        assert_eq!(p.bad, rgb(0xf3, 0x8b, 0xa8));
        assert_eq!(p.info, rgb(0x89, 0xb4, 0xfa));

        assert_full_palette_wcag_aa("mocha", p);

        assert_contrast(
            "mocha brand_stroke on brand_top",
            p.brand_stroke(),
            p.brand_top(),
            7.0,
        );
        assert_contrast(
            "mocha brand_stroke on brand_bot",
            p.brand_stroke(),
            p.brand_bot(),
            7.0,
        );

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
            assert_contrast(&format!("mocha {sem} on card_top"), fg, p.card_top, 7.0);
            assert_contrast(&format!("mocha {sem} on win"), fg, p.win, 7.0);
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
