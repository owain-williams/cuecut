//! Embedded assets served to GPUI (`img("brand/...")`).
use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub const LOGOMARK_OFFWHITE: &str = "brand/logomark-offwhite.png";
pub const LOGOMARK_BLACK: &str = "brand/logomark-black.png";

const FILES: [(&str, &[u8]); 2] = [
    (
        LOGOMARK_OFFWHITE,
        include_bytes!("../../../assets/brand/001.1_RG_2021_LOGOMARK_OFFWHITE.png"),
    ),
    (
        LOGOMARK_BLACK,
        include_bytes!("../../../assets/brand/001.1_RG_2021_LOGOMARK_BLACK.png"),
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
    }
}
