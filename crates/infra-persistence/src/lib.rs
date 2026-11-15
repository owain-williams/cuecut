//! Project repository adapter (STUB — to be implemented).
use application::{PortError, ProjectRepository, ProjectSummary};
use domain::{Project, ProjectId};
use std::path::PathBuf;

/// Directory where project JSON files live by default (per-user app data dir).
pub fn default_projects_dir() -> PathBuf {
    PathBuf::from("projects")
}

#[derive(Debug, Clone)]
pub struct JsonProjectRepository { dir: PathBuf }

impl JsonProjectRepository {
    pub fn new(dir: PathBuf) -> Self { Self { dir } }
    pub fn dir(&self) -> &PathBuf { &self.dir }
}

impl ProjectRepository for JsonProjectRepository {
    fn list(&self) -> Result<Vec<ProjectSummary>, PortError> { Ok(vec![]) }
    fn load(&self, id: ProjectId) -> Result<Project, PortError> { Err(PortError::NotFound(id.as_uuid().to_string())) }
    fn save(&self, _p: &Project) -> Result<(), PortError> { Err(PortError::Other("not implemented".into())) }
    fn delete(&self, _id: ProjectId) -> Result<(), PortError> { Ok(()) }
}
