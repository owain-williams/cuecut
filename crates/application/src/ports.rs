use crate::{
    audio::{AudioBuffer, AudioInfo},
    error::PortError,
};
use domain::{Marker, Project, ProjectId};
use std::path::Path;

/// Reads markers from a MIDI file, resolving tick positions to absolute seconds
/// using the file's tempo map. Markers are returned sorted by time (stable).
pub trait MarkerSource: Send + Sync {
    fn read_markers(&self, midi_path: &Path) -> Result<Vec<Marker>, PortError>;
}

/// Random-access audio file reader.
///
/// Designed so callers never need the whole file in memory: [`probe`](Self::probe) reads
/// only the header, and [`read_frames`](Self::read_frames) seeks to and decodes just the
/// requested range. Peak memory is therefore proportional to the largest range requested,
/// not to the file size.
pub trait AudioReader: Send + Sync {
    /// Header only: sample rate, channels, sample format and total frame count.
    fn probe(&self, wav_path: &Path) -> Result<AudioInfo, PortError>;

    /// Decode frames `[start_frame, end_frame)`. The range is clamped to the file
    /// (`end_frame` past EOF yields a shorter buffer; `start_frame >= frames` yields an empty one).
    fn read_frames(
        &self,
        wav_path: &Path,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<AudioBuffer, PortError>;

    /// Decode the whole file. Convenience only: allocates the full file as f32.
    fn read(&self, wav_path: &Path) -> Result<AudioBuffer, PortError> {
        let info = self.probe(wav_path)?;
        self.read_frames(wav_path, 0, info.frames)
    }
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
