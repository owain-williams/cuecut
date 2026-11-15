use crate::error::DomainError;

/// Absolute time from the start of the session/WAV, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Seconds(f64);

impl Seconds {
    pub fn new(value: f64) -> Result<Self, DomainError> {
        if !value.is_finite() || value < 0.0 {
            return Err(DomainError::InvalidTime(value));
        }
        Ok(Self(value))
    }
    pub fn value(&self) -> f64 {
        self.0
    }
    /// Convert to a sample frame index (rounded to nearest frame).
    pub fn to_frame(&self, sample_rate: u32) -> u64 {
        (self.0 * sample_rate as f64).round() as u64
    }
}

/// A MIDI marker after tempo-map resolution (the adapter converts ticks to seconds).
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub position: Seconds,
    pub label: String,
}

/// An in/out pair: the span of one asset.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub start: Seconds,
    pub end: Seconds,
    /// Label of the "in" marker (informational).
    pub label: String,
}

impl Region {
    pub fn duration(&self) -> f64 {
        self.end.value() - self.start.value()
    }
}

/// Pair markers in time order: (1st,2nd) = asset 1, (3rd,4th) = asset 2, ...
///
/// Rules: at least one pair, an even count, each out strictly after its in,
/// and regions must not overlap (touching is allowed).
pub fn pair_markers(markers: &[Marker]) -> Result<Vec<Region>, DomainError> {
    if markers.is_empty() {
        return Err(DomainError::NoMarkers);
    }
    if !markers.len().is_multiple_of(2) {
        return Err(DomainError::OddMarkerCount(markers.len()));
    }
    let mut sorted: Vec<&Marker> = markers.iter().collect();
    // Stable sort keeps the file order for markers at the identical time.
    sorted.sort_by(|a, b| a.position.value().total_cmp(&b.position.value()));

    let mut regions: Vec<Region> = Vec::with_capacity(sorted.len() / 2);
    for (index, [inn, out]) in sorted.as_chunks::<2>().0.iter().enumerate() {
        let (inn, out) = (*inn, *out);
        if out.position.value() <= inn.position.value() {
            return Err(DomainError::EmptyOrInvertedRegion {
                index,
                start: inn.position.value(),
                end: out.position.value(),
            });
        }
        if let Some(prev) = regions.last() {
            if inn.position.value() < prev.end.value() {
                return Err(DomainError::OverlappingRegions { index });
            }
        }
        regions.push(Region {
            start: inn.position,
            end: out.position,
            label: inn.label.clone(),
        });
    }
    Ok(regions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(t: f64) -> Marker {
        Marker {
            position: Seconds::new(t).unwrap(),
            label: format!("m{t}"),
        }
    }

    #[test]
    fn pairs_in_time_order() {
        let r = pair_markers(&[m(5.0), m(1.0), m(2.0), m(6.0)]).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].start.value(), 1.0);
        assert_eq!(r[0].end.value(), 2.0);
        assert_eq!(r[1].start.value(), 5.0);
    }

    #[test]
    fn rejects_odd_and_empty() {
        assert_eq!(pair_markers(&[]), Err(DomainError::NoMarkers));
        assert_eq!(pair_markers(&[m(1.0)]), Err(DomainError::OddMarkerCount(1)));
    }

    #[test]
    fn rejects_zero_length_region() {
        assert!(matches!(
            pair_markers(&[m(1.0), m(1.0)]),
            Err(DomainError::EmptyOrInvertedRegion { index: 0, .. })
        ));
    }

    #[test]
    fn touching_regions_are_allowed() {
        assert!(pair_markers(&[m(0.0), m(1.0), m(1.0), m(2.0)]).is_ok());
    }

    #[test]
    fn seconds_to_frame() {
        assert_eq!(Seconds::new(1.5).unwrap().to_frame(48_000), 72_000);
    }
}
