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
        "region {index} ({start:.3}s–{end:.3}s) extends past the end of the WAV ({duration:.3}s)"
    )]
    RegionBeyondAudio {
        index: usize,
        start: f64,
        end: f64,
        duration: f64,
    },
    #[error("written, but could not be read back to measure its loudness: {source}")]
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
