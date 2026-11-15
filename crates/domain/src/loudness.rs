use crate::error::DomainError;

/// Integrated loudness in LUFS (EBU R128 / ITU-R BS.1770). Valid target range -70..=0.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Lufs(f64);

impl Lufs {
    pub const MIN: f64 = -70.0;
    pub const MAX: f64 = 0.0;

    pub fn new(value: f64) -> Result<Self, DomainError> {
        if !value.is_finite() || !(Self::MIN..=Self::MAX).contains(&value) {
            return Err(DomainError::LufsOutOfRange(value));
        }
        Ok(Self(value))
    }
    pub fn value(&self) -> f64 {
        self.0
    }
}

/// Gain in decibels.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Decibels(f64);

impl Decibels {
    pub fn new(value: f64) -> Self {
        Self(value)
    }
    pub fn value(&self) -> f64 {
        self.0
    }
    /// Linear amplitude multiplier for this gain.
    pub fn linear(&self) -> f64 {
        10f64.powf(self.0 / 20.0)
    }

    /// The gain rule: LUFS is a log-scale measure, so a uniform gain of
    /// `target - measured` dB moves integrated loudness exactly onto target.
    /// `measured` is a raw measurement (may be outside the target range, e.g. -80).
    pub fn to_reach(target: Lufs, measured: f64) -> Result<Self, DomainError> {
        if !measured.is_finite() {
            return Err(DomainError::SilentAudio);
        }
        Ok(Self(target.value() - measured))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_out_of_range_lufs() {
        assert!(Lufs::new(1.0).is_err());
        assert!(Lufs::new(-71.0).is_err());
        assert!(Lufs::new(f64::NAN).is_err());
        assert!(Lufs::new(-23.0).is_ok());
    }

    #[test]
    fn gain_is_target_minus_measured() {
        let g = Decibels::to_reach(Lufs::new(-16.0).unwrap(), -22.5).unwrap();
        assert!((g.value() - 6.5).abs() < 1e-12);
        assert!((Decibels::new(-6.0).linear() - 0.501187).abs() < 1e-5);
    }

    #[test]
    fn silent_audio_is_an_error() {
        let t = Lufs::new(-16.0).unwrap();
        assert_eq!(
            Decibels::to_reach(t, f64::NEG_INFINITY),
            Err(DomainError::SilentAudio)
        );
    }
}
