use crate::{
    error::ProjectServiceError,
    ports::{ProjectRepository, ProjectSummary},
};
use domain::{
    infer_asset_names, AssetId, AssetPrefix, Lufs, MarkerSelection, Project, ProjectId, ProjectName,
};
use std::{path::PathBuf, sync::Arc};

/// Project CRUD + duplication use cases.
#[derive(Clone)]
pub struct ProjectService {
    repo: Arc<dyn ProjectRepository>,
}

impl ProjectService {
    pub fn new(repo: Arc<dyn ProjectRepository>) -> Self {
        Self { repo }
    }

    pub fn list(&self) -> Result<Vec<ProjectSummary>, ProjectServiceError> {
        Ok(self.repo.list()?)
    }

    pub fn load(&self, id: ProjectId) -> Result<Project, ProjectServiceError> {
        Ok(self.repo.load(id)?)
    }

    pub fn create(
        &self,
        name: &str,
        prefix: &str,
        output_dir: PathBuf,
    ) -> Result<Project, ProjectServiceError> {
        let p = Project::new(
            ProjectName::new(name)?,
            AssetPrefix::new(prefix)?,
            output_dir,
        );
        self.repo.save(&p)?;
        Ok(p)
    }

    pub fn save(&self, project: &Project) -> Result<(), ProjectServiceError> {
        Ok(self.repo.save(project)?)
    }

    /// Duplicate a stored project. Name defaults to "<name> copy".
    pub fn duplicate(
        &self,
        id: ProjectId,
        new_name: Option<&str>,
    ) -> Result<Project, ProjectServiceError> {
        let src = self.repo.load(id)?;
        let name = match new_name {
            Some(n) => ProjectName::new(n)?,
            None => ProjectName::new(format!("{} copy", src.name().as_str()))?,
        };
        let copy = src.duplicate(name);
        self.repo.save(&copy)?;
        Ok(copy)
    }

    /// Create one asset per checked marker pair, named from the marker labels (project
    /// prefix stripped, see [`infer_asset_names`]), appended in pair order, then persist.
    /// `project` is only changed if both the domain rules and the save succeed.
    pub fn add_assets_from_selection(
        &self,
        project: &mut Project,
        selection: &MarkerSelection,
        target_lufs: Lufs,
    ) -> Result<Vec<AssetId>, ProjectServiceError> {
        let names = infer_asset_names(selection, project.asset_prefix())?;
        let mut next = project.clone();
        let ids = next.add_assets_from_names(names, target_lufs)?;
        self.repo.save(&next)?;
        *project = next;
        Ok(ids)
    }

    pub fn delete(&self, id: ProjectId) -> Result<(), ProjectServiceError> {
        Ok(self.repo.delete(id)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::PortError;
    use domain::{AssetName, Marker, Seconds};
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemRepo {
        saved: Mutex<Vec<Project>>,
        fail: bool,
    }
    impl ProjectRepository for MemRepo {
        fn list(&self) -> Result<Vec<ProjectSummary>, PortError> {
            Ok(vec![])
        }
        fn load(&self, _: ProjectId) -> Result<Project, PortError> {
            Err(PortError::NotFound("p".into()))
        }
        fn save(&self, p: &Project) -> Result<(), PortError> {
            if self.fail {
                return Err(PortError::Other("disk full".into()));
            }
            self.saved.lock().unwrap().push(p.clone());
            Ok(())
        }
        fn delete(&self, _: ProjectId) -> Result<(), PortError> {
            Ok(())
        }
    }

    fn selection() -> MarkerSelection {
        let labels = ["mus_x_punch_1_in", "mus_x_punch_1_out", "noise"];
        let mut s = MarkerSelection::new(
            labels
                .iter()
                .enumerate()
                .map(|(i, l)| Marker {
                    position: Seconds::new(i as f64).unwrap(),
                    label: l.to_string(),
                })
                .collect(),
        );
        s.check_only([0, 1]);
        s
    }

    #[test]
    fn creates_assets_from_selection_and_saves() {
        let repo = Arc::new(MemRepo::default());
        let svc = ProjectService::new(repo.clone());
        let mut p = Project::new(
            ProjectName::new("P").unwrap(),
            AssetPrefix::new("mus_x").unwrap(),
            "/o".into(),
        );
        let target = Lufs::new(-16.0).unwrap();
        let ids = svc
            .add_assets_from_selection(&mut p, &selection(), target)
            .unwrap();
        assert_eq!(ids.len(), 1);
        assert_eq!(p.assets()[0].name, AssetName::new("punch_1").unwrap());
        assert_eq!(repo.saved.lock().unwrap().last(), Some(&p));
    }

    #[test]
    fn leaves_project_unchanged_when_save_fails() {
        let svc = ProjectService::new(Arc::new(MemRepo {
            fail: true,
            ..Default::default()
        }));
        let mut p = Project::new(
            ProjectName::new("P").unwrap(),
            AssetPrefix::new("mus_x").unwrap(),
            "/o".into(),
        );
        let target = Lufs::new(-16.0).unwrap();
        assert!(svc
            .add_assets_from_selection(&mut p, &selection(), target)
            .is_err());
        assert!(p.assets().is_empty());
    }
}
