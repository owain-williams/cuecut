use crate::{audio::AudioBuffer, error::PortError};
use domain::{Marker, Project, ProjectId};
use std::path::Path;

/// Reads markers from a MIDI file, resolving tick positions to absolute seconds
/// using the file's tempo map. Markers are returned sorted by time (stable).
pub trait MarkerSource: Send + Sync {
    fn read_markers(&self, midi_path: &Path) -> Result<Vec<Marker>, PortError>;
}

pub trait AudioReader: Send + Sync {
    fn read(&self, wav_path: &Path) -> Result<AudioBuffer, PortError>;
}

/// Writes a WAV in `buffer.format`. Integer formats are clamped to full scale.
/// Must create parent directories if missing.
pub trait AudioWriter: Send + Sync {
    fn write(&self, wav_path: &Path, buffer: &AudioBuffer) -> Result<(), PortError>;

    /// Whether a file already exists at `wav_path` (used to warn before overwriting).
    fn exists(&self, wav_path: &Path) -> bool {
        wav_path.exists()
    }
}

/// ITU-R BS.1770 / EBU R128 integrated loudness. Returns `f64::NEG_INFINITY`
/// for silence or audio shorter than one 400 ms gating block.
pub trait LoudnessMeter: Send + Sync {
    fn integrated_lufs(&self, buffer: &AudioBuffer) -> Result<f64, PortError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub name: String,
    pub asset_count: usize,
}

pub trait ProjectRepository: Send + Sync {
    fn list(&self) -> Result<Vec<ProjectSummary>, PortError>;
    fn load(&self, id: ProjectId) -> Result<Project, PortError>;
    /// Insert or overwrite.
    fn save(&self, project: &Project) -> Result<(), PortError>;
    fn delete(&self, id: ProjectId) -> Result<(), PortError>;
}
