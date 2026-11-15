//! WAV I/O and loudness adapters.
//!
//! * [`WavReader`] / [`WavWriter`] use `hound`: PCM integer 8/16/24/32-bit and IEEE float
//!   32-bit, any channel count and sample rate, including `WAVE_FORMAT_EXTENSIBLE` headers.
//! * [`Ebur128Meter`] uses `ebur128` (ITU-R BS.1770-4 / EBU R128 integrated loudness).
//!
//! Known limitations (inherited from `hound`):
//! * Plain RIFF only: RF64 / BW64 (files > 4 GiB) are rejected. BWF files (RIFF with
//!   `bext`/`iXML` chunks) are read fine; those extra chunks are not preserved on write.
//! * 64-bit float WAVs are not supported.
//! * The whole file is decoded into memory as f32 (4 bytes per sample).

use application::{AudioBuffer, AudioReader, AudioWriter, LoudnessMeter, PortError, SampleFormat};
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::Path,
};

fn path_str(p: &Path) -> String {
    p.display().to_string()
}

fn map_hound(p: &Path, e: hound::Error) -> PortError {
    match e {
        hound::Error::IoError(io) if io.kind() == io::ErrorKind::NotFound => {
            PortError::NotFound(path_str(p))
        }
        hound::Error::IoError(io) => PortError::Io {
            path: path_str(p),
            message: io.to_string(),
        },
        other => PortError::InvalidFormat {
            path: path_str(p),
            message: other.to_string(),
        },
    }
}

fn map_io(p: &Path, e: io::Error) -> PortError {
    PortError::Io {
        path: path_str(p),
        message: e.to_string(),
    }
}

// ---------------------------------------------------------------------------------------------
// Reader
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Default, Clone)]
pub struct WavReader;

impl WavReader {
    pub fn new() -> Self {
        Self
    }
}

impl AudioReader for WavReader {
    fn read(&self, p: &Path) -> Result<AudioBuffer, PortError> {
        let mut reader = hound::WavReader::open(p).map_err(|e| map_hound(p, e))?;
        let spec = reader.spec();
        if spec.channels == 0 {
            return Err(PortError::InvalidFormat {
                path: path_str(p),
                message: "zero channels".into(),
            });
        }
        // `len()` is the total sample count from the data-chunk header: preallocate once.
        let mut samples: Vec<f32> = Vec::with_capacity(reader.len() as usize);
        let format = match spec.sample_format {
            hound::SampleFormat::Float => {
                if spec.bits_per_sample != 32 {
                    return Err(PortError::InvalidFormat {
                        path: path_str(p),
                        message: format!("unsupported float bit depth {}", spec.bits_per_sample),
                    });
                }
                for s in reader.samples::<f32>() {
                    samples.push(s.map_err(|e| map_hound(p, e))?);
                }
                SampleFormat::Float { bits: 32 }
            }
            hound::SampleFormat::Int => {
                let bits = spec.bits_per_sample;
                if !(8..=32).contains(&bits) {
                    return Err(PortError::InvalidFormat {
                        path: path_str(p),
                        message: format!("unsupported integer bit depth {bits}"),
                    });
                }
                let scale = 1.0 / (1u64 << (bits - 1)) as f64;
                for s in reader.samples::<i32>() {
                    let v = s.map_err(|e| map_hound(p, e))?;
                    samples.push((v as f64 * scale) as f32);
                }
                SampleFormat::Int { bits }
            }
        };
        Ok(AudioBuffer {
            sample_rate: spec.sample_rate,
            channels: spec.channels,
            format,
            samples,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Writer
// ---------------------------------------------------------------------------------------------

/// Convert a normalised sample to a signed integer of `bits` width:
/// `round(x * 2^(bits-1))` clamped to `[-2^(bits-1), 2^(bits-1) - 1]`. NaN -> 0.
///
/// The scale is the exact inverse of the reader's `/ 2^(bits-1)`, so integer audio
/// survives read -> write bit-exactly (no 1-LSB drift per generation). +1.0 maps to
/// full-scale positive (`2^(bits-1) - 1`) via the clamp.
fn to_int(x: f32, bits: u16) -> i32 {
    let full = (1i64 << (bits - 1)) as f64;
    let x = x as f64;
    if x.is_nan() {
        return 0;
    }
    (x * full).round().clamp(-full, full - 1.0) as i32
}

#[derive(Debug, Default, Clone)]
pub struct WavWriter;

impl WavWriter {
    pub fn new() -> Self {
        Self
    }
}

impl AudioWriter for WavWriter {
    /// Writes atomically: encodes to a temp file in the target directory, then renames it
    /// over the target (replacing any existing file, on Windows too).
    fn write(&self, p: &Path, b: &AudioBuffer) -> Result<(), PortError> {
        let invalid = |message: String| PortError::InvalidFormat {
            path: path_str(p),
            message,
        };
        if b.channels == 0 {
            return Err(invalid("zero channels".into()));
        }
        if !b.samples.len().is_multiple_of(b.channels as usize) {
            return Err(invalid(
                "sample count is not a multiple of the channel count".into(),
            ));
        }
        let (sample_format, bits) = match b.format {
            SampleFormat::Float { bits: 32 } => (hound::SampleFormat::Float, 32),
            SampleFormat::Int { bits } if (8..=32).contains(&bits) => {
                (hound::SampleFormat::Int, bits)
            }
            other => return Err(invalid(format!("unsupported output format {other:?}"))),
        };
        let spec = hound::WavSpec {
            channels: b.channels,
            sample_rate: b.sample_rate,
            bits_per_sample: bits,
            sample_format,
        };

        let dir = match p.parent() {
            Some(d) if !d.as_os_str().is_empty() => d,
            _ => Path::new("."),
        };
        fs::create_dir_all(dir).map_err(|e| map_io(dir, e))?;
        let file_name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let tmp = tempfile::Builder::new()
            .prefix(&format!(".{file_name}."))
            .suffix(".tmp")
            .tempfile_in(dir)
            .map_err(|e| map_io(dir, e))?;

        {
            let mut w = hound::WavWriter::new(BufWriter::new(tmp.as_file()), spec)
                .map_err(|e| map_hound(p, e))?;
            match sample_format {
                hound::SampleFormat::Float => {
                    for &s in &b.samples {
                        w.write_sample(s).map_err(|e| map_hound(p, e))?;
                    }
                }
                hound::SampleFormat::Int => {
                    for &s in &b.samples {
                        w.write_sample(to_int(s, bits))
                            .map_err(|e| map_hound(p, e))?;
                    }
                }
            }
            w.finalize().map_err(|e| map_hound(p, e))?;
        }
        let mut f = tmp.as_file();
        f.flush().map_err(|e| map_io(p, e))?;
        f.sync_all().map_err(|e| map_io(p, e))?;
        // On drop of an un-persisted temp file (error paths above) the temp file is removed.
        tmp.persist(p).map_err(|e| map_io(p, e.error))?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Loudness
// ---------------------------------------------------------------------------------------------

/// Frames fed to the meter per call (bounded memory per call, independent of input length).
const CHUNK_FRAMES: usize = 65_536;

#[derive(Debug, Default, Clone)]
pub struct Ebur128Meter;

impl Ebur128Meter {
    pub fn new() -> Self {
        Self
    }
}

impl LoudnessMeter for Ebur128Meter {
    fn integrated_lufs(&self, b: &AudioBuffer) -> Result<f64, PortError> {
        let other = |e: ebur128::Error| PortError::Other(format!("loudness meter: {e}"));
        if b.channels == 0 || b.sample_rate == 0 {
            return Ok(f64::NEG_INFINITY);
        }
        // Shorter than one 400 ms gating block: no integrated loudness.
        if b.frames() * 10 < b.sample_rate as u64 * 4 {
            return Ok(f64::NEG_INFINITY);
        }
        let mut meter = ebur128::EbuR128::new(b.channels as u32, b.sample_rate, ebur128::Mode::I)
            .map_err(other)?;
        if b.channels == 6 {
            use ebur128::Channel::*;
            meter
                .set_channel_map(&[Left, Right, Center, Unused, LeftSurround, RightSurround])
                .map_err(other)?;
        }
        let ch = b.channels as usize;
        let usable = b.frames() as usize * ch;
        for chunk in b.samples[..usable].chunks(CHUNK_FRAMES * ch) {
            meter.add_frames_f32(chunk).map_err(other)?;
        }
        let l = meter.loudness_global().map_err(other)?;
        Ok(if l.is_finite() { l } else { f64::NEG_INFINITY })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn sine(
        sr: u32,
        channels: u16,
        secs: f64,
        freq: f64,
        amp: f64,
        format: SampleFormat,
    ) -> AudioBuffer {
        let frames = (sr as f64 * secs) as usize;
        let mut samples = Vec::with_capacity(frames * channels as usize);
        for i in 0..frames {
            let v = (amp * (2.0 * PI * freq * i as f64 / sr as f64).sin()) as f32;
            for _ in 0..channels {
                samples.push(v);
            }
        }
        AudioBuffer {
            sample_rate: sr,
            channels,
            format,
            samples,
        }
    }

    fn round_trip(format: SampleFormat, lsb: f32) {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("rt.wav");
        let mut b = sine(44_100, 2, 0.1, 440.0, 0.9, format);
        b.samples.extend([1.0, -1.0, 0.0, 0.5]);
        WavWriter::new().write(&p, &b).unwrap();
        let r = WavReader::new().read(&p).unwrap();
        assert_eq!(r.format, format);
        assert_eq!(r.channels, 2);
        assert_eq!(r.sample_rate, 44_100);
        assert_eq!(r.samples.len(), b.samples.len());
        for (a, c) in b.samples.iter().zip(&r.samples) {
            assert!((a - c).abs() <= lsb, "{format:?}: {a} vs {c}");
        }
    }

    #[test]
    fn round_trip_int16() {
        round_trip(SampleFormat::Int { bits: 16 }, 1.0 / 32768.0);
    }
    #[test]
    fn round_trip_int24() {
        round_trip(SampleFormat::Int { bits: 24 }, 1.0 / 8_388_608.0);
    }
    #[test]
    fn round_trip_int32() {
        // f32 has a 24-bit mantissa, so 1 LSB of 32-bit is below f32 resolution near 1.0;
        // allow 1 LSB plus f32 rounding.
        round_trip(
            SampleFormat::Int { bits: 32 },
            1.0 / 2_147_483_648.0 + f32::EPSILON,
        );
    }
    #[test]
    fn round_trip_int8() {
        round_trip(SampleFormat::Int { bits: 8 }, 1.0 / 128.0);
    }
    #[test]
    fn round_trip_float32() {
        round_trip(SampleFormat::Float { bits: 32 }, 0.0);
    }

    #[test]
    fn int_conversion_rounds_and_clamps() {
        assert_eq!(to_int(1.0, 24), 8_388_607);
        assert_eq!(to_int(-1.0, 24), -8_388_608);
        assert_eq!(to_int(2.0, 24), 8_388_607);
        assert_eq!(to_int(-2.0, 24), -8_388_608);
        assert_eq!(to_int(0.5 / 8_388_608.0, 24), 1);
        assert_eq!(to_int(0.49 / 8_388_608.0, 24), 0);
        assert_eq!(to_int(5.0, 16), 32_767);
        assert_eq!(to_int(-5.0, 16), -32_768);
        assert_eq!(to_int(9.0, 32), i32::MAX);
        assert_eq!(to_int(-9.0, 32), i32::MIN);
        assert_eq!(to_int(f32::NAN, 16), 0);
    }

    #[test]
    fn integer_files_survive_read_write_bit_exactly() {
        let dir = tempfile::tempdir().unwrap();
        let (a, c) = (dir.path().join("a.wav"), dir.path().join("c.wav"));
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        };
        let raw = [-8_388_608, -8_388_607, -1, 0, 1, 4_194_304, 8_388_607];
        let mut w = hound::WavWriter::create(&a, spec).unwrap();
        for s in raw {
            w.write_sample(s).unwrap();
        }
        w.finalize().unwrap();
        WavWriter::new()
            .write(&c, &WavReader::new().read(&a).unwrap())
            .unwrap();
        let back: Vec<i32> = hound::WavReader::open(&c)
            .unwrap()
            .samples::<i32>()
            .map(|s| s.unwrap())
            .collect();
        assert_eq!(back, raw);
    }

    #[test]
    fn writer_clamps_over_full_scale() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("clip.wav");
        let b = AudioBuffer {
            sample_rate: 48_000,
            channels: 1,
            format: SampleFormat::Int { bits: 16 },
            samples: vec![1.5, -1.5, 3.0],
        };
        WavWriter::new().write(&p, &b).unwrap();
        let raw: Vec<i32> = hound::WavReader::open(&p)
            .unwrap()
            .samples::<i32>()
            .map(|s| s.unwrap())
            .collect();
        assert_eq!(raw, vec![32_767, -32_768, 32_767]);
    }

    #[test]
    fn writer_creates_nested_dirs_and_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a").join("b").join("c").join("out.wav");
        let mut b = sine(
            48_000,
            1,
            0.01,
            440.0,
            0.5,
            SampleFormat::Float { bits: 32 },
        );
        WavWriter::new().write(&p, &b).unwrap();
        b.samples.truncate(10);
        WavWriter::new().write(&p, &b).unwrap();
        assert_eq!(WavReader::new().read(&p).unwrap().samples.len(), 10);
        // No temp files left behind.
        assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn reader_missing_file_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            WavReader::new().read(&dir.path().join("nope.wav")),
            Err(PortError::NotFound(_))
        ));
    }

    #[test]
    fn meter_dual_mono_full_scale_sine_is_zero_lufs() {
        let b = sine(
            48_000,
            2,
            10.0,
            997.0,
            1.0,
            SampleFormat::Float { bits: 32 },
        );
        let l = Ebur128Meter::new().integrated_lufs(&b).unwrap();
        assert!(l.abs() < 0.1, "got {l}");
    }

    #[test]
    fn meter_mono_full_scale_sine_is_minus_3() {
        let b = sine(
            48_000,
            1,
            10.0,
            997.0,
            1.0,
            SampleFormat::Float { bits: 32 },
        );
        let l = Ebur128Meter::new().integrated_lufs(&b).unwrap();
        assert!((l + 3.01).abs() < 0.1, "got {l}");
    }

    #[test]
    fn meter_51_ignores_lfe() {
        // Signal only in LFE (channel 4) -> silent for loudness purposes.
        let mut b = sine(48_000, 6, 2.0, 997.0, 0.0, SampleFormat::Float { bits: 32 });
        let s = sine(48_000, 1, 2.0, 997.0, 1.0, SampleFormat::Float { bits: 32 });
        for (i, v) in s.samples.iter().enumerate() {
            b.samples[i * 6 + 3] = *v;
        }
        assert_eq!(
            Ebur128Meter::new().integrated_lufs(&b).unwrap(),
            f64::NEG_INFINITY
        );
    }

    #[test]
    fn meter_silence_is_neg_infinity() {
        let b = sine(48_000, 2, 2.0, 997.0, 0.0, SampleFormat::Int { bits: 24 });
        assert_eq!(
            Ebur128Meter::new().integrated_lufs(&b).unwrap(),
            f64::NEG_INFINITY
        );
    }

    #[test]
    fn meter_short_clip_is_neg_infinity() {
        let b = sine(48_000, 2, 0.1, 997.0, 1.0, SampleFormat::Int { bits: 24 });
        assert_eq!(
            Ebur128Meter::new().integrated_lufs(&b).unwrap(),
            f64::NEG_INFINITY
        );
    }
}
