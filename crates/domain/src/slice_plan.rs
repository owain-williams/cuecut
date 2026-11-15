use crate::{asset::AssetDefinition, error::DomainError, marker::Region, project::Project};

/// One unit of work: cut `region` from the source, normalise to the asset's target, save as `file_name`.
#[derive(Debug, Clone, PartialEq)]
pub struct SliceJob {
    pub asset: AssetDefinition,
    pub region: Region,
    pub file_name: String,
}

/// Match regions to the project's assets by order (region n -> asset n).
pub fn plan_slices(project: &Project, regions: &[Region]) -> Result<Vec<SliceJob>, DomainError> {
    let assets = project.assets();
    if assets.len() != regions.len() {
        return Err(DomainError::AssetCountMismatch {
            regions: regions.len(),
            assets: assets.len(),
        });
    }
    Ok(assets
        .iter()
        .zip(regions)
        .map(|(asset, region)| SliceJob {
            asset: asset.clone(),
            region: region.clone(),
            file_name: project.output_file_name(asset),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pair_markers, AssetName, AssetPrefix, Lufs, Marker, ProjectName, Seconds};

    fn project(n: usize) -> Project {
        let mut p = Project::new(
            ProjectName::new("P").unwrap(),
            AssetPrefix::new("VO").unwrap(),
            "/out".into(),
        );
        for i in 0..n {
            p.add_asset(
                AssetName::new(format!("line{i}")).unwrap(),
                Lufs::new(-16.0).unwrap(),
            )
            .unwrap();
        }
        p
    }

    fn regions(n: usize) -> Vec<Region> {
        let ms: Vec<Marker> = (0..n * 2)
            .map(|i| Marker {
                position: Seconds::new(i as f64).unwrap(),
                label: String::new(),
            })
            .collect();
        pair_markers(&ms).unwrap()
    }

    #[test]
    fn matches_by_order() {
        let jobs = plan_slices(&project(2), &regions(2)).unwrap();
        assert_eq!(jobs[0].file_name, "VO_line0.wav");
        assert_eq!(jobs[1].region.start.value(), 2.0);
    }

    #[test]
    fn count_mismatch() {
        assert_eq!(
            plan_slices(&project(3), &regions(2)),
            Err(DomainError::AssetCountMismatch {
                regions: 2,
                assets: 3
            })
        );
    }
}
