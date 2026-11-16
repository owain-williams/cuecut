//! Embedded assets served to GPUI (`svg().path(...)`, `Icon::default().path(...)`).
use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// cuecut brand artwork. Single-colour SVGs, tinted by the element's text colour.
/// Regenerate the mark with `scripts/brand-mark.swift`, the wordmark with
/// `scripts/wordmark.py`.
pub const MARK: &str = "brand/mark.svg";
pub const WORDMARK: &str = "brand/wordmark.svg";
/// Width / height of the wordmark's viewBox (ink bounds).
pub const WORDMARK_ASPECT: f32 = 3415. / 704.;

/// Lucide icons (ISC licence) used by the results screen and checkboxes. Paths match
/// `gpui_component::IconName` where one exists.
pub const ICON_ON_TARGET: &str = "icons/circle-check.svg";
pub const ICON_OFF_TARGET: &str = "icons/circle-alert.svg";
pub const ICON_CLIPPED: &str = "icons/triangle-alert.svg";
pub const ICON_FAILED: &str = "icons/circle-x.svg";
pub const ICON_AS_RECORDED: &str = "icons/circle-minus.svg";
pub const ICON_FOLDER_OPEN: &str = "icons/folder-open.svg";
pub const ICON_CLIPBOARD: &str = "icons/clipboard.svg";

const FILES: [(&str, &[u8]); 11] = [
    (
        MARK,
        include_bytes!("../../../assets/brand/cuecut-mark.svg"),
    ),
    (
        WORDMARK,
        include_bytes!("../../../assets/brand/cuecut-wordmark.svg"),
    ),
    (
        ICON_ON_TARGET,
        include_bytes!("../../../assets/icons/ui/circle-check.svg"),
    ),
    (
        ICON_OFF_TARGET,
        include_bytes!("../../../assets/icons/ui/circle-alert.svg"),
    ),
    (
        ICON_CLIPPED,
        include_bytes!("../../../assets/icons/ui/triangle-alert.svg"),
    ),
    (
        ICON_FAILED,
        include_bytes!("../../../assets/icons/ui/circle-x.svg"),
    ),
    (
        ICON_AS_RECORDED,
        include_bytes!("../../../assets/icons/ui/circle-minus.svg"),
    ),
    (
        ICON_FOLDER_OPEN,
        include_bytes!("../../../assets/icons/ui/folder-open.svg"),
    ),
    (
        ICON_CLIPBOARD,
        include_bytes!("../../../assets/icons/ui/clipboard.svg"),
    ),
    // `IconName::Plus`, on "Add asset".
    (
        "icons/plus.svg",
        include_bytes!("../../../assets/icons/ui/plus.svg"),
    ),
    // gpui-component draws `IconName::Check` inside checked checkboxes (marker picker).
    (
        "icons/check.svg",
        include_bytes!("../../../assets/icons/ui/check.svg"),
    ),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(FILES
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_embedded_icons() {
        assert!(Assets.load("missing.png").unwrap().is_none());
        assert_eq!(Assets.list("brand/").unwrap().len(), 2);
        for art in Assets.list("brand/").unwrap() {
            let bytes = Assets.load(&art).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"), "{art}");
        }
        let bytes = Assets.load(WORDMARK).unwrap().unwrap();
        let wordmark = std::str::from_utf8(&bytes).unwrap();
        // WORDMARK_ASPECT must match the viewBox after a regenerate.
        assert!(wordmark.contains(" 3415 704\""));
        for icon in Assets.list("icons/").unwrap() {
            let bytes = Assets.load(&icon).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"), "{icon}");
        }
        assert_eq!(Assets.list("icons/").unwrap().len(), 9);
        use gpui_component::IconNamed;
        for icon in [
            gpui_component::IconName::Check,
            gpui_component::IconName::Plus,
        ] {
            assert!(Assets.load(icon.path().as_ref()).unwrap().is_some());
        }
    }
}
