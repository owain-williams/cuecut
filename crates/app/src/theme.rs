//! cuecut theme on top of gpui-component's default light/dark themes.
//!
//! Clean neutral surfaces (the stock palette), so the brand colours read as meaning:
//! the cuecut red-orange is the one action colour (primary buttons, selection, focus
//! ring, progress bar), teal means on target, amber means a warning. Danger is a
//! crimson on the other side of red from the primary, and danger buttons are always
//! outlined, so a destructive control never looks like the main action.
use gpui::{rgb, rgba, Hsla, Window};
use gpui_component::{Theme, ThemeMode};

/// Brand palette, from the cuecut brand sheet.
pub const FLAME: u32 = 0xDB2A02;
pub const INK: u32 = 0x120F0E;
// The sheet's cream (#FBEBD0) appears only in the app icon. Its amber (#EE9525)
// and teal (#20615B) are used directly where they pass AA, and deepened or lifted
// where they don't (see `warning` and `success`).

/// Colours that differ per mode. Plain `0xRRGGBB` so contrast can be unit tested.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub primary: u32,
    pub primary_hover: u32,
    pub primary_active: u32,
    pub primary_foreground: u32,
    pub danger: u32,
    pub danger_hover: u32,
    pub danger_active: u32,
    pub danger_foreground: u32,
    /// Clipped / off-target text and icons (amber family).
    pub warning: u32,
    /// "On target" text and icons (teal family).
    pub success: u32,
    pub background: u32,
    pub foreground: u32,
    pub sidebar: u32,
    pub muted_foreground: u32,
}

pub const LIGHT: Palette = Palette {
    primary: FLAME,
    primary_hover: 0xC72602,
    primary_active: 0xB82302,
    primary_foreground: 0xFFFFFF,
    danger: 0x9F1239,
    danger_hover: 0x881337,
    danger_active: 0x701A2E,
    danger_foreground: 0xFFFFFF,
    warning: 0x9A5800,
    success: 0x20615B,
    background: 0xFFFFFF,
    foreground: INK,
    sidebar: 0xF5F5F4,
    muted_foreground: 0x5E5956,
};

pub const DARK: Palette = Palette {
    primary: FLAME,
    primary_hover: 0xC72602,
    primary_active: 0xB82302,
    primary_foreground: 0xFFFFFF,
    danger: 0xFB7185,
    danger_hover: 0xFDA4AF,
    danger_active: 0xF43F5E,
    danger_foreground: 0x1C0A05,
    warning: 0xEE9525,
    success: 0x5FB3A8,
    background: 0x141212,
    foreground: 0xF5F3F1,
    sidebar: 0x0E0C0C,
    muted_foreground: 0xA8A29E,
};

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn ca(hex: u32, alpha: f32) -> Hsla {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    rgba((hex << 8) | a).into()
}

/// Match the OS light/dark appearance and re-apply the cuecut colours.
pub fn sync(window: &mut Window, cx: &mut gpui::App) {
    Theme::sync_system_appearance(Some(window), cx);
    let theme = Theme::global_mut(cx);
    let p = if theme.mode == ThemeMode::Dark {
        DARK
    } else {
        LIGHT
    };
    theme.primary = c(p.primary);
    theme.primary_hover = c(p.primary_hover);
    theme.primary_active = c(p.primary_active);
    theme.primary_foreground = c(p.primary_foreground);
    theme.ring = c(p.primary);
    theme.selection = ca(p.primary, 0.3);
    theme.progress_bar = c(p.primary);
    theme.slider_bar = c(p.primary);
    theme.caret = c(p.foreground);
    theme.list_active = ca(p.primary, 0.12);
    theme.list_active_border = c(p.primary);
    theme.table_active = ca(p.primary, 0.12);
    theme.table_active_border = c(p.primary);
    theme.sidebar_primary = c(p.primary);
    theme.sidebar_primary_foreground = c(p.primary_foreground);
    theme.link = c(p.primary);
    theme.drag_border = c(p.primary);
    theme.drop_target = ca(p.primary, 0.1);
    theme.switch = c(p.primary);

    theme.danger = c(p.danger);
    theme.danger_hover = c(p.danger_hover);
    theme.danger_active = c(p.danger_active);
    theme.danger_foreground = c(p.danger_foreground);
    theme.warning = c(p.warning);
    theme.success = c(p.success);

    theme.background = c(p.background);
    theme.foreground = c(p.foreground);
    theme.sidebar = c(p.sidebar);
    theme.sidebar_foreground = c(p.foreground);
    theme.muted_foreground = c(p.muted_foreground);
    window.refresh();
}

#[cfg(test)]
/// WCAG 2.x contrast ratio between two opaque `0xRRGGBB` colours.
pub fn contrast_ratio(a: u32, b: u32) -> f64 {
    fn channel(v: u32) -> f64 {
        let s = v as f64 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    fn luminance(hex: u32) -> f64 {
        0.2126 * channel((hex >> 16) & 0xFF)
            + 0.7152 * channel((hex >> 8) & 0xFF)
            + 0.0722 * channel(hex & 0xFF)
    }
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
/// `fg` at `alpha` over `bg`, as `0xRRGGBB` (how tinted rows are painted).
pub fn blend(fg: u32, bg: u32, alpha: f64) -> u32 {
    let ch = |v: u32, shift: u32| ((v >> shift) & 0xFF) as f64;
    [16, 8, 0].iter().fold(0, |acc, &s| {
        let v = (ch(fg, s) * alpha + ch(bg, s) * (1.0 - alpha)).round() as u32;
        acc | (v << s)
    })
}

/// Opacity of the tinted background behind clipped-warning report rows.
pub const WARNING_ROW_ALPHA: f32 = 0.15;
/// Opacity of the tinted background behind failed / unmatched rows.
pub const DANGER_ROW_ALPHA: f32 = 0.12;

#[cfg(test)]
mod tests {
    use super::*;

    const AA: f64 = 4.5;

    #[test]
    fn primary_button_text_meets_aa() {
        for p in [LIGHT, DARK] {
            for bg in [p.primary, p.primary_hover, p.primary_active] {
                assert!(contrast_ratio(p.primary_foreground, bg) >= AA, "{bg:06x}");
            }
            for bg in [p.danger, p.danger_hover, p.danger_active] {
                assert!(contrast_ratio(p.danger_foreground, bg) >= AA, "{bg:06x}");
            }
        }
    }

    #[test]
    fn tinted_rows_meet_aa() {
        for p in [LIGHT, DARK] {
            let warn_row = blend(p.warning, p.background, WARNING_ROW_ALPHA as f64);
            assert!(
                contrast_ratio(p.warning, warn_row) >= AA,
                "warning {warn_row:06x}"
            );
            assert!(contrast_ratio(p.foreground, warn_row) >= AA);
            let danger_row = blend(p.danger, p.background, DANGER_ROW_ALPHA as f64);
            assert!(
                contrast_ratio(p.danger, danger_row) >= AA,
                "danger {danger_row:06x}"
            );
        }
    }

    #[test]
    fn body_and_muted_text_meet_aa() {
        for p in [LIGHT, DARK] {
            assert!(contrast_ratio(p.foreground, p.background) >= AA);
            assert!(contrast_ratio(p.muted_foreground, p.background) >= AA);
            assert!(contrast_ratio(p.muted_foreground, p.sidebar) >= AA);
            assert!(contrast_ratio(p.success, p.background) >= AA);
            assert!(contrast_ratio(p.warning, p.background) >= AA);
            assert!(contrast_ratio(p.danger, p.background) >= AA);
        }
    }

    #[test]
    fn danger_is_distinct_from_primary() {
        // Both are reds, so keep them on opposite sides of red: the primary leans
        // orange (green above blue), danger leans crimson (blue above green), and
        // they differ in lightness too.
        let channels = |hex: u32| ((hex >> 16) & 0xFF, (hex >> 8) & 0xFF, hex & 0xFF);
        for p in [LIGHT, DARK] {
            let (r, g, b) = channels(p.primary);
            assert!(
                r > g && g > b,
                "primary {:06x} is not orange-red",
                p.primary
            );
            let (r, g, b) = channels(p.danger);
            assert!(r > b && b > g, "danger {:06x} is not crimson", p.danger);
            assert!(
                contrast_ratio(p.danger, p.primary) >= 1.4,
                "{:06x}",
                p.danger
            );
        }
    }

    #[test]
    fn blend_endpoints() {
        assert_eq!(blend(0xFF0000, 0x0000FF, 1.0), 0xFF0000);
        assert_eq!(blend(0xFF0000, 0x0000FF, 0.0), 0x0000FF);
    }
}
