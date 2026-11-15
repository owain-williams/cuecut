//! Domain layer for the Riot asset slicer.
//!
//! Pure business rules: no IO, no audio/MIDI libraries, no UI.
//!
//! * [`project::Project`] is the aggregate root. It owns an ordered list of
//!   [`asset::AssetDefinition`]s, the asset file-name prefix and output folder.
//! * [`marker`] turns raw markers (already converted to seconds by an adapter)
//!   into validated in/out [`marker::Region`]s.
//! * [`slice_plan`] matches regions to assets and produces [`slice_plan::SliceJob`]s.
//! * [`loudness`] holds the LUFS / gain value objects and the gain rule.

pub mod asset;
pub mod error;
pub mod loudness;
pub mod marker;
pub mod project;
pub mod slice_plan;

pub use asset::{AssetDefinition, AssetId, AssetName};
pub use error::DomainError;
pub use loudness::{Decibels, Lufs};
pub use marker::{pair_markers, Marker, Region, Seconds};
pub use project::{AssetPrefix, Project, ProjectId, ProjectName};
pub use slice_plan::{plan_slices, SliceJob};
