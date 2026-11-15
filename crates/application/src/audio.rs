/// On-disk sample encoding. Preserved from input to output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    Int { bits: u16 },
    Float { bits: u16 },
}

impl SampleFormat {
    pub fn is_float(&self) -> bool {
        matches!(self, SampleFormat::Float { .. })
    }
}

/// Header-level facts about an audio file, available without decoding any samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub format: SampleFormat,
    /// Total frames (samples per channel).
    pub frames: u64,
}

impl AudioInfo {
    pub fn duration_seconds(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frames as f64 / self.sample_rate as f64
        }
    }
}

/// Decoded PCM, interleaved, normalised to f32 in [-1.0, 1.0] for integer sources.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub format: SampleFormat,
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    pub fn frames(&self) -> u64 {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() as u64 / self.channels as u64
        }
    }

    pub fn duration_seconds(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frames() as f64 / self.sample_rate as f64
        }
    }

    /// Copy frames `[start, end)` (clamped to the buffer) into a new buffer with the same format.
    pub fn slice_frames(&self, start: u64, end: u64) -> AudioBuffer {
        let total = self.frames();
        let (s, e) = (start.min(total), end.min(total).max(start.min(total)));
        let ch = self.channels as usize;
        AudioBuffer {
            samples: self.samples[s as usize * ch..e as usize * ch].to_vec(),
            ..self.clone_header()
        }
    }

    fn clone_header(&self) -> AudioBuffer {
        AudioBuffer {
            sample_rate: self.sample_rate,
            channels: self.channels,
            format: self.format,
            samples: Vec::new(),
        }
    }

    /// Multiply every sample by `linear`.
    pub fn apply_gain(&mut self, linear: f64) {
        let g = linear as f32;
        for s in &mut self.samples {
            *s *= g;
        }
    }

    /// Absolute sample peak (not true-peak).
    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(n_frames: usize) -> AudioBuffer {
        AudioBuffer {
            sample_rate: 10,
            channels: 2,
            format: SampleFormat::Int { bits: 24 },
            samples: (0..n_frames * 2).map(|i| i as f32 / 100.0).collect(),
        }
    }

    #[test]
    fn slice_is_frame_aligned_and_clamped() {
        let b = buf(10);
        let s = b.slice_frames(2, 4);
        assert_eq!(s.samples, vec![0.04, 0.05, 0.06, 0.07]);
        assert_eq!(b.slice_frames(8, 100).frames(), 2);
        assert_eq!(b.slice_frames(50, 100).frames(), 0);
    }

    #[test]
    fn gain_and_peak() {
        let mut b = buf(2);
        b.apply_gain(2.0);
        assert!((b.peak() - 0.06).abs() < 1e-6);
        assert_eq!(b.duration_seconds(), 0.2);
    }
}
