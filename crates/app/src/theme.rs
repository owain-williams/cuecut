//! Riot-branded theme on top of gpui-component's default light/dark themes.
//!
//! Restrained: the stock neutral palette stays; the brand red (sampled from
//! `assets/brand/001.1_RG_2021_LOGOMARK_RED.png`) becomes the primary/accent colour
//! (primary buttons, selection, focus ring, progress bar). Danger is shifted to a
//! darker vermilion (light) / coral (dark) so errors never read as primary actions.
use gpui::{rgb, rgba, Hsla, Window};
use gpui_component::{Theme, ThemeMode};

/// Riot red, sampled from the RED logomark PNG.
pub const RIOT_RED: u32 = 0xEB0029;
/// Riot off-white, sampled from the OFFWHITE logomark PNG.
pub const RIOT_OFFWHITE: u32 = 0xF1F5F1;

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
    pub warning: u32,
    /// "On target" text and icons on the results screen.
    pub success: u32,
    pub background: u32,
    pub foreground: u32,
    pub sidebar: u32,
    pub muted_foreground: u32,
}

pub const LIGHT: Palette = Palette {
    primary: RIOT_RED,
    primary_hover: 0xD10025,
    primary_active: 0xB80020,
    // White, not off-white: off-white on Riot red is 4.2:1, white is 4.6:1 (AA).
    primary_foreground: 0xFFFFFF,
    danger: 0xB42318,
    danger_hover: 0x9A1D14,
    danger_active: 0x801810,
    danger_foreground: 0xFFFFFF,
    // Dark amber, so the clipped-warning text stays readable on its pale row.
    warning: 0x92400E,
    success: 0x15803D,
    background: 0xFFFFFF,
    foreground: 0x0A0A0A,
    sidebar: RIOT_OFFWHITE,
    muted_foreground: 0x5F5F5F,
};

pub const DARK: Palette = Palette {
    primary: RIOT_RED,
    primary_hover: 0xD10025,
    primary_active: 0xB80020,
    primary_foreground: 0xFFFFFF,
    danger: 0xFF7A59,
    danger_hover: 0xFF8F73,
    danger_active: 0xE8694A,
    danger_foreground: 0x1C0A05,
    warning: 0xFBBF24,
    success: 0x4ADE80,
    background: 0x0A0A0A,
    foreground: RIOT_OFFWHITE,
    sidebar: 0x121212,
    muted_foreground: 0xA3A3A3,
};

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn ca(hex: u32, alpha: f32) -> Hsla {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    rgba((hex << 8) | a).into()
}

/// Match the OS light/dark appearance and re-apply the brand colours.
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
    theme.sidebar_primary = c(p.primary);
    theme.sidebar_primary_foreground = c(p.primary_foreground);

    theme.danger = c(p.danger);
    theme.danger_hover = c(p.danger_hover);
    theme.danger_active = c(p.danger_active);
    theme.danger_foreground = c(p.danger_foreground);
    theme.warning = c(p.warning);
    theme.success = c(p.success);

    theme.background = c(p.background);
    theme.foreground = c(p.foreground);
    theme.sidebar = c(p.sidebar);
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
    fn danger_is_distinct_from_brand_red() {
        // Different enough in lightness that a danger control never reads as primary.
        for p in [LIGHT, DARK] {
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
