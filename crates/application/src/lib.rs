//! Application layer: use cases and the ports (traits) that infrastructure implements.
//!
//! Dependency rule: this crate depends only on `domain`. Adapters live in
//! `infra-*` crates and are wired together in the `app` crate (composition root).

pub mod audio;
pub mod error;
pub mod ports;
pub mod process;
pub mod projects;

pub use audio::{AudioBuffer, SampleFormat};
pub use error::{PortError, ProcessError, ProjectServiceError};
pub use ports::{
    AudioReader, AudioWriter, LoudnessMeter, MarkerSource, ProjectRepository, ProjectSummary,
};
pub use process::{AssetOutcome, AssetResult, ProcessProgress, ProcessProject, ProcessReport};
pub use projects::ProjectService;
