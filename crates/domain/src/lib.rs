//! Domain layer for the Riot asset slicer.
//!
//! Pure business rules: no IO, no audio/MIDI libraries, no UI.
//!
//! * [`project::Project`] is the aggregate root. It owns an ordered list of
//!   [`asset::AssetDefinition`]s, the asset file-name prefix and output folder.
//! * [`marker`] turns raw markers (already converted to seconds by an adapter)
//!   into validated in/out [`marker::Region`]s.
//! * [`marker_selection`] holds which markers the user checked (only those are paired),
//!   the best-guess pre-check and asset-name inference from marker labels.
//! * [`slice_plan`] matches regions to assets and produces [`slice_plan::SliceJob`]s.
//! * [`loudness`] holds the LUFS / gain value objects and the gain rule.

pub mod asset;
pub mod error;
pub mod loudness;
pub mod marker;
pub mod marker_selection;
pub mod project;
pub mod slice_plan;

pub use asset::{AssetDefinition, AssetId, AssetName};
pub use error::DomainError;
pub use loudness::{Decibels, Lufs};
pub use marker::{pair_markers, Marker, Region, Seconds};
pub use marker_selection::{
    infer_asset_names, infer_pair_name, strip_prefix, suggest_selection, MarkerRole,
    MarkerSelection, PairSlot, Suggestion, SuggestionBasis, LABEL_SEPARATORS,
};
pub use project::{AssetPrefix, Project, ProjectId, ProjectName};
pub use slice_plan::{plan_slices, SliceJob};
