//! MIDI marker adapter (STUB — to be implemented).
use application::{MarkerSource, PortError};
use domain::Marker;
use std::path::Path;

#[derive(Debug, Default, Clone)]
pub struct MidiMarkerSource;

impl MidiMarkerSource {
    pub fn new() -> Self { Self }
}

impl MarkerSource for MidiMarkerSource {
    fn read_markers(&self, _midi_path: &Path) -> Result<Vec<Marker>, PortError> {
        Err(PortError::Other("MIDI reading not implemented yet".into()))
    }
}
