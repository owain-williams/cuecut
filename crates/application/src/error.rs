use domain::DomainError;
use thiserror::Error;

/// Error surfaced by an adapter. Adapters map their library errors into this.
#[derive(Debug, Error)]
pub enum PortError {
    #[error("I/O error on {path}: {message}")]
    Io { path: String, message: String },
    #[error("invalid or unsupported file {path}: {message}")]
    InvalidFormat { path: String, message: String },
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Port(#[from] PortError),
    #[error(
        "Region {} ({start:.3}s to {end:.3}s) ends after the WAV does ({duration:.3}s). Check that the MIDI and WAV come from the same session and start position.",
        index + 1
    )]
    RegionBeyondAudio {
        index: usize,
        start: f64,
        end: f64,
        duration: f64,
    },
    #[error("Written, but the file could not be read back to measure its loudness ({source}). Check the output folder, then process again.")]
    Verify {
        path: std::path::PathBuf,
        #[source]
        source: PortError,
    },
}

#[derive(Debug, Error)]
pub enum ProjectServiceError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Port(#[from] PortError),
}
