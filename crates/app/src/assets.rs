//! Embedded assets served to GPUI (`img("brand/...")`).
use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub const LOGOMARK_OFFWHITE: &str = "brand/logomark-offwhite.png";
pub const LOGOMARK_BLACK: &str = "brand/logomark-black.png";

/// Lucide icons (ISC licence) used by the results screen and checkboxes. Paths match
/// `gpui_component::IconName` where one exists.
pub const ICON_ON_TARGET: &str = "icons/circle-check.svg";
pub const ICON_OFF_TARGET: &str = "icons/circle-alert.svg";
pub const ICON_CLIPPED: &str = "icons/triangle-alert.svg";
pub const ICON_FAILED: &str = "icons/circle-x.svg";
pub const ICON_FOLDER_OPEN: &str = "icons/folder-open.svg";

const FILES: [(&str, &[u8]); 8] = [
    (
        LOGOMARK_OFFWHITE,
        include_bytes!("../../../assets/brand/001.1_RG_2021_LOGOMARK_OFFWHITE.png"),
    ),
    (
        LOGOMARK_BLACK,
        include_bytes!("../../../assets/brand/001.1_RG_2021_LOGOMARK_BLACK.png"),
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
        ICON_FOLDER_OPEN,
        include_bytes!("../../../assets/icons/ui/folder-open.svg"),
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
    fn serves_embedded_pngs() {
        for path in [LOGOMARK_OFFWHITE, LOGOMARK_BLACK] {
            let bytes = Assets.load(path).unwrap().expect("asset present");
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        }
        assert!(Assets.load("missing.png").unwrap().is_none());
        assert_eq!(Assets.list("brand/").unwrap().len(), 2);
        for icon in Assets.list("icons/").unwrap() {
            let bytes = Assets.load(&icon).unwrap().unwrap();
            assert!(bytes.starts_with(b"<svg"), "{icon}");
        }
        assert_eq!(Assets.list("icons/").unwrap().len(), 6);
        use gpui_component::IconNamed;
        assert!(Assets
            .load(gpui_component::IconName::Check.path().as_ref())
            .unwrap()
            .is_some());
    }
}
