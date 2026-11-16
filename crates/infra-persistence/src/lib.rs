//! Project repository adapter: one pretty-printed JSON file per project,
//! `<dir>/<project uuid>.json`.
//!
//! The on-disk format is a versioned DTO ([`ProjectFileV2`]) that is kept
//! separate from the domain types, so the domain stays free of serde and the
//! file format can evolve independently. Loading goes through
//! [`Project::restore`], so domain invariants are re-checked on every read.
use application::{PortError, ProjectRepository, ProjectSummary};
use domain::{
    AssetDefinition, AssetId, AssetName, AssetPrefix, DomainError, Lufs, Project, ProjectId,
    ProjectName,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

/// Current on-disk schema version.
///
/// * 1: the original format.
/// * 2: adds `normalise` per asset. Bumped so an older build refuses these files
///   loudly instead of loading them, dropping the field on save and turning
///   normalisation back on.
pub const SCHEMA_VERSION: u32 = 2;

/// Oldest version this build still reads. A version 1 file has no `normalise` field,
/// which means every asset is normalised; it is saved back as version 2.
const OLDEST_READABLE_VERSION: u32 = 1;

const EXTENSION: &str = "json";

/// Directory where project JSON files live by default (per-user app data dir).
///
/// macOS: `~/Library/Application Support/cuecut/projects`
/// Windows: `%APPDATA%\cuecut\data\projects`
/// Falls back to `./projects` if no home directory can be determined.
pub fn default_projects_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "cuecut")
        .map(|d| d.data_dir().join("projects"))
        .unwrap_or_else(|| PathBuf::from("projects"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProjectFileV2 {
    schema_version: u32,
    id: Uuid,
    name: String,
    asset_prefix: String,
    output_dir: PathBuf,
    assets: Vec<AssetDtoV2>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AssetDtoV2 {
    id: Uuid,
    name: String,
    target_lufs: f64,
    /// New in version 2; absent in version 1 files, where it means `true`.
    #[serde(default = "default_normalise")]
    normalise: bool,
}

fn default_normalise() -> bool {
    true
}

/// Only used to peek at the version before committing to a full parse.
#[derive(Deserialize)]
struct VersionProbe {
    schema_version: u32,
}

impl ProjectFileV2 {
    fn from_domain(p: &Project) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            id: p.id().as_uuid(),
            name: p.name().as_str().to_string(),
            asset_prefix: p.asset_prefix().as_str().to_string(),
            output_dir: p.output_dir().clone(),
            assets: p
                .assets()
                .iter()
                .map(|a| AssetDtoV2 {
                    id: a.id.as_uuid(),
                    name: a.name.as_str().to_string(),
                    target_lufs: a.target_lufs.value(),
                    normalise: a.normalise,
                })
                .collect(),
        }
    }

    fn into_domain(self) -> Result<Project, DomainError> {
        let assets = self
            .assets
            .into_iter()
            .map(|a| {
                Ok(AssetDefinition {
                    id: AssetId::from_uuid(a.id),
                    name: AssetName::new(a.name)?,
                    target_lufs: Lufs::new(a.target_lufs)?,
                    normalise: a.normalise,
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;
        Project::restore(
            ProjectId::from_uuid(self.id),
            ProjectName::new(self.name)?,
            AssetPrefix::new(self.asset_prefix)?,
            self.output_dir,
            assets,
        )
    }
}

#[derive(Debug, Clone)]
pub struct JsonProjectRepository {
    dir: PathBuf,
}

impl JsonProjectRepository {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
    pub fn dir(&self) -> &PathBuf {
        &self.dir
    }

    fn path_for(&self, id: ProjectId) -> PathBuf {
        self.dir.join(format!("{}.{EXTENSION}", id.as_uuid()))
    }

    fn read_file(path: &Path) -> Result<ProjectFileV2, PortError> {
        let bytes = fs::read(path).map_err(|e| io_err(path, e))?;
        let invalid = |message: String| PortError::InvalidFormat {
            path: display(path),
            message,
        };
        let probe: VersionProbe =
            serde_json::from_slice(&bytes).map_err(|e| invalid(e.to_string()))?;
        if !(OLDEST_READABLE_VERSION..=SCHEMA_VERSION).contains(&probe.schema_version) {
            return Err(invalid(format!(
                "unsupported schema_version {} (this build understands \
                 {OLDEST_READABLE_VERSION} to {SCHEMA_VERSION})",
                probe.schema_version
            )));
        }
        serde_json::from_slice(&bytes).map_err(|e| invalid(e.to_string()))
    }
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

fn io_err(path: &Path, e: io::Error) -> PortError {
    if e.kind() == io::ErrorKind::NotFound {
        PortError::NotFound(display(path))
    } else {
        PortError::Io {
            path: display(path),
            message: e.to_string(),
        }
    }
}

/// Write `bytes` to a temp file next to `path`, fsync, then rename over `path`.
/// `fs::rename` replaces an existing destination on both Unix and Windows.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PortError> {
    let tmp = path.with_extension(format!("{EXTENSION}.tmp"));
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    result.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        PortError::Io {
            path: display(path),
            message: e.to_string(),
        }
    })
}

impl ProjectRepository for JsonProjectRepository {
    /// All readable projects, sorted by name (case-insensitive). Files that cannot be
    /// read or parsed are skipped so one corrupt file does not hide the rest.
    fn list(&self) -> Result<Vec<ProjectSummary>, PortError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io_err(&self.dir, e)),
        };
        let mut out: Vec<ProjectSummary> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == EXTENSION) && p.is_file())
            .filter_map(|p| Self::read_file(&p).ok())
            .map(|f| ProjectSummary {
                id: ProjectId::from_uuid(f.id),
                name: f.name,
                asset_count: f.assets.len(),
            })
            .collect();
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.as_uuid().cmp(&b.id.as_uuid()))
        });
        Ok(out)
    }

    fn load(&self, id: ProjectId) -> Result<Project, PortError> {
        let path = self.path_for(id);
        let file = Self::read_file(&path)?;
        if file.id != id.as_uuid() {
            return Err(PortError::InvalidFormat {
                path: display(&path),
                message: format!(
                    "file contains project {} but was stored as {}",
                    file.id,
                    id.as_uuid()
                ),
            });
        }
        file.into_domain().map_err(|e| PortError::InvalidFormat {
            path: display(&path),
            message: e.to_string(),
        })
    }

    fn save(&self, project: &Project) -> Result<(), PortError> {
        fs::create_dir_all(&self.dir).map_err(|e| io_err(&self.dir, e))?;
        let path = self.path_for(project.id());
        let mut json = serde_json::to_vec_pretty(&ProjectFileV2::from_domain(project))
            .map_err(|e| PortError::Other(format!("serialising project: {e}")))?;
        json.push(b'\n');
        write_atomic(&path, &json)
    }

    fn delete(&self, id: ProjectId) -> Result<(), PortError> {
        let path = self.path_for(id);
        fs::remove_file(&path).map_err(|e| io_err(&path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> (tempfile::TempDir, JsonProjectRepository) {
        let dir = tempfile::tempdir().unwrap();
        let repo = JsonProjectRepository::new(dir.path().join("projects"));
        (dir, repo)
    }

    fn project(name: &str, assets: &[(&str, f64)]) -> Project {
        let mut p = Project::new(
            ProjectName::new(name).unwrap(),
            AssetPrefix::new("VO_Guide").unwrap(),
            PathBuf::from("out").join("dir"),
        );
        for (n, l) in assets {
            p.add_asset(AssetName::new(n).unwrap(), Lufs::new(*l).unwrap())
                .unwrap();
        }
        p
    }

    #[test]
    fn round_trips_project_with_ordered_assets() {
        let (_d, repo) = repo();
        let p = project(
            "Guide",
            &[("Zed", -16.0), ("Attack", -23.5), ("Move", -18.0)],
        );
        repo.save(&p).unwrap();
        let loaded = repo.load(p.id()).unwrap();
        assert_eq!(loaded, p);
        let names: Vec<_> = loaded.assets().iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Zed", "Attack", "Move"]);
    }

    #[test]
    fn writes_pretty_versioned_json_named_by_uuid() {
        let (_d, repo) = repo();
        let p = project("Guide", &[("Attack", -16.0)]);
        repo.save(&p).unwrap();
        let path = repo.dir().join(format!("{}.json", p.id().as_uuid()));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains('\n'), "should be pretty-printed");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema_version"], 2);
        assert_eq!(v["assets"][0]["normalise"], true);
        assert_eq!(v["name"], "Guide");
        assert_eq!(v["asset_prefix"], "VO_Guide");
        assert_eq!(v["assets"][0]["name"], "Attack");
        assert_eq!(v["assets"][0]["target_lufs"], -16.0);
        // no temp file left behind
        let leftovers: Vec<_> = fs::read_dir(repo.dir()).unwrap().collect();
        assert_eq!(leftovers.len(), 1);
    }

    #[test]
    fn save_overwrites() {
        let (_d, repo) = repo();
        let mut p = project("Guide", &[]);
        repo.save(&p).unwrap();
        p.rename(ProjectName::new("Renamed").unwrap());
        repo.save(&p).unwrap();
        assert_eq!(repo.load(p.id()).unwrap().name().as_str(), "Renamed");
        assert_eq!(repo.list().unwrap().len(), 1);
    }

    #[test]
    fn list_sorts_by_name_and_skips_unreadable() {
        let (_d, repo) = repo();
        assert!(
            repo.list().unwrap().is_empty(),
            "missing dir lists as empty"
        );
        repo.save(&project("beta", &[("a", -16.0)])).unwrap();
        repo.save(&project("Alpha", &[])).unwrap();
        repo.save(&project("Gamma", &[("a", -16.0), ("b", -16.0)]))
            .unwrap();
        fs::write(repo.dir().join("garbage.json"), "{ not json").unwrap();
        fs::write(
            repo.dir().join(format!("{}.json", Uuid::new_v4())),
            r#"{"schema_version":99}"#,
        )
        .unwrap();
        fs::write(repo.dir().join("notes.txt"), "ignored").unwrap();
        let list = repo.list().unwrap();
        let names: Vec<_> = list.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "beta", "Gamma"]);
        assert_eq!(list[2].asset_count, 2);
    }

    #[test]
    fn normalise_flag_round_trips_and_defaults_on_for_older_files() {
        let (_d, repo) = repo();
        let mut p = project("Guide", &[("a", -16.0), ("b", -16.0)]);
        let b = p.assets()[1].id;
        p.set_asset_normalise(b, false).unwrap();
        repo.save(&p).unwrap();
        let loaded = repo.load(p.id()).unwrap();
        assert!(loaded.assets()[0].normalise);
        assert!(!loaded.assets()[1].normalise);

        // A file saved before the flag existed loads with normalisation on.
        let id = Uuid::new_v4();
        let old = serde_json::json!({
            "schema_version": 1, "id": id, "name": "P", "asset_prefix": "", "output_dir": "o",
            "assets": [{"id": Uuid::new_v4(), "name": "a", "target_lufs": -16.0}]
        });
        fs::write(repo.dir().join(format!("{id}.json")), old.to_string()).unwrap();
        assert!(repo.load(ProjectId::from_uuid(id)).unwrap().assets()[0].normalise);

        // Saved again, it is upgraded to the current version.
        let upgraded = repo.load(ProjectId::from_uuid(id)).unwrap();
        repo.save(&upgraded).unwrap();
        let text = fs::read_to_string(repo.dir().join(format!("{id}.json"))).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema_version"], SCHEMA_VERSION);
    }

    #[test]
    fn load_missing_is_not_found() {
        let (_d, repo) = repo();
        assert!(matches!(
            repo.load(ProjectId::new()),
            Err(PortError::NotFound(_))
        ));
    }

    #[test]
    fn load_maps_domain_violations_to_invalid_format() {
        let (_d, repo) = repo();
        let id = Uuid::new_v4();
        fs::create_dir_all(repo.dir()).unwrap();
        let body = serde_json::json!({
            "schema_version": 1, "id": id, "name": "P", "asset_prefix": "", "output_dir": "o",
            "assets": [
                {"id": Uuid::new_v4(), "name": "a", "target_lufs": -16.0},
                {"id": Uuid::new_v4(), "name": "A", "target_lufs": -16.0}
            ]
        });
        fs::write(repo.dir().join(format!("{id}.json")), body.to_string()).unwrap();
        assert!(matches!(
            repo.load(ProjectId::from_uuid(id)),
            Err(PortError::InvalidFormat { .. })
        ));

        let bad_lufs = serde_json::json!({
            "schema_version": 1, "id": id, "name": "P", "asset_prefix": "", "output_dir": "o",
            "assets": [{"id": Uuid::new_v4(), "name": "a", "target_lufs": 5.0}]
        });
        fs::write(repo.dir().join(format!("{id}.json")), bad_lufs.to_string()).unwrap();
        assert!(matches!(
            repo.load(ProjectId::from_uuid(id)),
            Err(PortError::InvalidFormat { .. })
        ));
    }

    #[test]
    fn load_rejects_unknown_schema_version() {
        let (_d, repo) = repo();
        let p = project("Guide", &[]);
        repo.save(&p).unwrap();
        let path = repo.dir().join(format!("{}.json", p.id().as_uuid()));
        let text = fs::read_to_string(&path)
            .unwrap()
            .replace("\"schema_version\": 2", "\"schema_version\": 3");
        fs::write(&path, text).unwrap();
        assert!(matches!(
            repo.load(p.id()),
            Err(PortError::InvalidFormat { .. })
        ));
    }

    #[test]
    fn delete_removes_file() {
        let (_d, repo) = repo();
        let p = project("Guide", &[]);
        repo.save(&p).unwrap();
        repo.delete(p.id()).unwrap();
        assert!(repo.list().unwrap().is_empty());
        assert!(matches!(repo.delete(p.id()), Err(PortError::NotFound(_))));
    }

    #[test]
    fn default_dir_ends_with_projects() {
        assert!(default_projects_dir().ends_with("projects"));
    }
}
