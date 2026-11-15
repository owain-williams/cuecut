//! WAV I/O and loudness adapters (STUB — to be implemented).
use application::{AudioBuffer, AudioReader, AudioWriter, LoudnessMeter, PortError};
use std::path::Path;

#[derive(Debug, Default, Clone)]
pub struct WavReader;
impl WavReader { pub fn new() -> Self { Self } }
impl AudioReader for WavReader {
    fn read(&self, _p: &Path) -> Result<AudioBuffer, PortError> { Err(PortError::Other("not implemented".into())) }
}

#[derive(Debug, Default, Clone)]
pub struct WavWriter;
impl WavWriter { pub fn new() -> Self { Self } }
impl AudioWriter for WavWriter {
    fn write(&self, _p: &Path, _b: &AudioBuffer) -> Result<(), PortError> { Err(PortError::Other("not implemented".into())) }
}

#[derive(Debug, Default, Clone)]
pub struct Ebur128Meter;
impl Ebur128Meter { pub fn new() -> Self { Self } }
impl LoudnessMeter for Ebur128Meter {
    fn integrated_lufs(&self, _b: &AudioBuffer) -> Result<f64, PortError> { Err(PortError::Other("not implemented".into())) }
}
