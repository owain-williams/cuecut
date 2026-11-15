use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DomainError {
    #[error("name must not be empty")]
    EmptyName,
    #[error("name contains characters not allowed in file names: {0:?}")]
    InvalidFileNameChars(String),
    #[error("target loudness {0} LUFS is out of range (-70.0 ..= 0.0)")]
    LufsOutOfRange(f64),
    #[error("time position must be finite and >= 0, got {0}")]
    InvalidTime(f64),
    #[error("MIDI contains {0} markers; expected an even number (one in + one out per asset)")]
    OddMarkerCount(usize),
    #[error("no markers found in MIDI file")]
    NoMarkers,
    #[error("region {index}: out marker ({end}s) is not after in marker ({start}s)")]
    EmptyOrInvertedRegion { index: usize, start: f64, end: f64 },
    #[error("region {index} overlaps the previous region")]
    OverlappingRegions { index: usize },
    #[error("MIDI defines {regions} regions but project defines {assets} assets")]
    AssetCountMismatch { regions: usize, assets: usize },
    #[error("asset index {0} out of range")]
    AssetIndexOutOfRange(usize),
    #[error("asset not found")]
    AssetNotFound,
    #[error("duplicate asset name {0:?}: output files would collide")]
    DuplicateAssetName(String),
    #[error("cannot compute gain: measured loudness is silent / -inf")]
    SilentAudio,
}
