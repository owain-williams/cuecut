//! Application layer: use cases and the ports (traits) that infrastructure implements.
//!
//! Dependency rule: this crate depends only on `domain`. Adapters live in
//! `infra-*` crates and are wired together in the `app` crate (composition root).
//!
//! # Memory
//!
//! [`ProcessProject`] never holds the whole source WAV in memory. It probes the file header
//! (via [`AudioReader::probe`]), validates every region against that duration before writing
//! anything, then decodes one region at a time with [`AudioReader::read_frames`]. Peak memory
//! is roughly the largest single slice (as f32, plus its gained copy being written), regardless
//! of how long the session recording is.

pub mod audio;
pub mod error;
pub mod ports;
pub mod process;
pub mod projects;

pub use audio::{AudioBuffer, AudioInfo, SampleFormat};
pub use error::{PortError, ProcessError, ProjectServiceError};
pub use ports::{
    AudioReader, AudioWriter, LoudnessMeter, MarkerSource, ProjectRepository, ProjectSummary,
};
pub use process::{AssetOutcome, AssetResult, ProcessProgress, ProcessProject, ProcessReport};
pub use projects::ProjectService;
