//! MIDI preview: detected regions shown beside the asset each one maps to.
use domain::{pair_markers, AssetDefinition, DomainError, Marker, Region};

/// Result of reading + pairing markers for the preview.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkerPreview {
    /// Reading the MIDI failed (I/O, parse) or pairing failed (odd count, overlap...).
    Error(String),
    Regions(Vec<Region>),
}

impl MarkerPreview {
    pub fn from_markers(markers: Result<Vec<Marker>, String>) -> Self {
        match markers {
            Err(e) => Self::Error(e),
            Ok(m) => match pair_markers(&m) {
                Ok(r) => Self::Regions(r),
                Err(e) => Self::Error(e.to_string()),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRow {
    pub index: usize,
    pub region: Option<Region>,
    pub asset_name: Option<String>,
}

impl PreviewRow {
    /// A row is a problem when a region has no asset or an asset has no region.
    pub fn is_unmatched(&self) -> bool {
        self.region.is_none() || self.asset_name.is_none()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewTable {
    pub rows: Vec<PreviewRow>,
    /// Set when region and asset counts differ (the domain's own error message).
    pub mismatch: Option<String>,
}

/// Region n maps to asset n (the same rule `plan_slices` applies). Rows extend to
/// the longer of the two lists so the user can see what is missing.
pub fn build_table(regions: &[Region], assets: &[AssetDefinition]) -> PreviewTable {
    let len = regions.len().max(assets.len());
    let rows = (0..len)
        .map(|i| PreviewRow {
            index: i,
            region: regions.get(i).cloned(),
            asset_name: assets.get(i).map(|a| a.name.as_str().to_string()),
        })
        .collect();
    let mismatch = (regions.len() != assets.len()).then(|| {
        DomainError::AssetCountMismatch {
            regions: regions.len(),
            assets: assets.len(),
        }
        .to_string()
    });
    PreviewTable { rows, mismatch }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{AssetName, Lufs, Seconds};

    fn marker(t: f64) -> Marker {
        Marker {
            position: Seconds::new(t).unwrap(),
            label: format!("m{t}"),
        }
    }
    fn asset(n: &str) -> AssetDefinition {
        AssetDefinition::new(AssetName::new(n).unwrap(), Lufs::new(-16.0).unwrap())
    }

    #[test]
    fn pairs_markers_or_reports_error() {
        let ok = MarkerPreview::from_markers(Ok(vec![marker(0.0), marker(1.0)]));
        assert!(matches!(ok, MarkerPreview::Regions(ref r) if r.len() == 1));
        let odd = MarkerPreview::from_markers(Ok(vec![marker(0.0)]));
        assert!(matches!(odd, MarkerPreview::Error(ref e) if e.contains("even")));
        let io = MarkerPreview::from_markers(Err("boom".into()));
        assert_eq!(io, MarkerPreview::Error("boom".into()));
    }

    #[test]
    fn table_maps_by_order_and_flags_mismatch() {
        let MarkerPreview::Regions(regions) = MarkerPreview::from_markers(Ok(vec![
            marker(0.0),
            marker(1.0),
            marker(2.0),
            marker(3.0),
        ])) else {
            panic!()
        };
        let t = build_table(&regions, &[asset("a"), asset("b")]);
        assert!(t.mismatch.is_none());
        assert_eq!(t.rows[1].asset_name.as_deref(), Some("b"));
        assert_eq!(t.rows[1].region.as_ref().unwrap().start.value(), 2.0);

        let t = build_table(&regions, &[asset("a"), asset("b"), asset("c")]);
        assert_eq!(t.rows.len(), 3);
        assert!(t.rows[2].is_unmatched());
        assert!(t.mismatch.unwrap().contains("2 regions"));
    }
}
