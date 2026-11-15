//! Composition root: the only place concrete adapters are chosen and wired to use cases.
use application::{MarkerSource, ProcessProject, ProjectService};
use infra_audio::{Ebur128Meter, WavReader, WavWriter};
use infra_midi::MidiMarkerSource;
use infra_persistence::JsonProjectRepository;
use std::{path::PathBuf, sync::Arc};

/// Use cases (and the one port the MIDI preview reads directly) handed to the UI.
#[derive(Clone)]
pub struct Services {
    pub projects: ProjectService,
    pub process: ProcessProject,
    /// Loads a MIDI file's markers; the user's checked subset (`domain::MarkerSelection`)
    /// is what `process` slices.
    pub markers: Arc<dyn MarkerSource>,
    /// Suggested output folder for newly created projects.
    pub default_output_dir: PathBuf,
}

impl Services {
    pub fn wire(projects_dir: PathBuf) -> Self {
        let repo = Arc::new(JsonProjectRepository::new(projects_dir));
        let markers: Arc<dyn MarkerSource> = Arc::new(MidiMarkerSource::new());
        let process = ProcessProject::new(
            Arc::new(WavReader::new()),
            Arc::new(WavWriter::new()),
            Arc::new(Ebur128Meter::new()),
        );
        Self {
            projects: ProjectService::new(repo),
            process,
            markers,
            default_output_dir: default_output_dir(),
        }
    }
}

/// `~/Documents/Riot Asset Slicer` (falls back to the home dir, then the CWD).
fn default_output_dir() -> PathBuf {
    let base = directories::UserDirs::new().map(|u| {
        u.document_dir()
            .map(PathBuf::from)
            .unwrap_or_else(|| u.home_dir().to_path_buf())
    });
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("Riot Asset Slicer")
}
