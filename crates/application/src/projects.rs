use crate::{
    error::ProjectServiceError,
    ports::{ProjectRepository, ProjectSummary},
};
use domain::{AssetPrefix, Project, ProjectId, ProjectName};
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

    pub fn delete(&self, id: ProjectId) -> Result<(), ProjectServiceError> {
        Ok(self.repo.delete(id)?)
    }
}
