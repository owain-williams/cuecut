use thiserror::Error;

/// Messages are shown to users as-is, so they are plain sentences that name the
/// problem and, where there is one, the fix. Region and pair numbers are 1-based.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum DomainError {
    #[error("Enter a name.")]
    EmptyName,
    #[error("Remove {} from the name: file names can't contain {}.", forbidden_in(.0), FORBIDDEN_LIST)]
    InvalidFileNameChars(String),
    #[error("Target must be between -70 and 0 LUFS (you entered {0}).")]
    LufsOutOfRange(f64),
    #[error("Marker times must be 0 or later (found {0}).")]
    InvalidTime(f64),
    #[error("{0} markers are checked. Check an even number: one In and one Out for each asset.")]
    OddMarkerCount(usize),
    #[error("No markers are checked. Check an In and an Out marker for each asset.")]
    NoMarkers,
    #[error("Region {}: the Out marker ({end}s) must come after the In marker ({start}s).", index + 1)]
    EmptyOrInvertedRegion { index: usize, start: f64, end: f64 },
    #[error("Region {} starts before region {index} ends. Uncheck markers so the regions don't overlap.", index + 1)]
    OverlappingRegions { index: usize },
    #[error("{regions} regions are checked but the project has {assets} assets. Check one In/Out pair per asset, or add or remove assets.")]
    AssetCountMismatch { regions: usize, assets: usize },
    #[error("Asset {} doesn't exist any more.", .0 + 1)]
    AssetIndexOutOfRange(usize),
    #[error("That asset doesn't exist any more.")]
    AssetNotFound,
    #[error("Another asset is already called \u{201c}{0}\u{201d}. Names must be unique because they become file names.")]
    DuplicateAssetName(String),
    #[error("This region is silent, so its loudness can't be measured. Check that the markers line up with the audio.")]
    SilentAudio,
}

/// How the forbidden characters are listed in messages.
const FORBIDDEN_LIST: &str = "< > : \" / \\ | ? *";

/// The forbidden characters found in `name`, e.g. `“:” and “?”`.
fn forbidden_in(name: &str) -> String {
    let mut found: Vec<String> = Vec::new();
    for c in name.chars() {
        let shown = if c.is_control() {
            "control characters".to_string()
        } else if crate::asset::FORBIDDEN_FILE_CHARS.contains(&c) {
            format!("\u{201c}{c}\u{201d}")
        } else {
            continue;
        };
        if !found.contains(&shown) {
            found.push(shown);
        }
    }
    match found.len() {
        0 => "the unsupported characters".into(),
        1 => found.remove(0),
        _ => {
            let last = found.pop().unwrap_or_default();
            format!("{} and {last}", found.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_name_the_problem_and_the_fix() {
        assert_eq!(
            DomainError::InvalidFileNameChars("a:b?c:".into()).to_string(),
            "Remove \u{201c}:\u{201d} and \u{201c}?\u{201d} from the name: file names can't contain < > : \" / \\ | ? *."
        );
        assert_eq!(
            DomainError::LufsOutOfRange(5.0).to_string(),
            "Target must be between -70 and 0 LUFS (you entered 5)."
        );
        assert!(!DomainError::OverlappingRegions { index: 1 }
            .to_string()
            .contains(".."));
    }
}
