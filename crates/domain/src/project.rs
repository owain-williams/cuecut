use crate::{
    asset::{validate_file_component, AssetDefinition, AssetId, AssetName},
    error::DomainError,
    loudness::Lufs,
};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProjectId(Uuid);

impl ProjectId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
    pub fn from_uuid(id: Uuid) -> Self {
        Self(id)
    }
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for ProjectId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectName(String);

impl ProjectName {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, DomainError> {
        let t = raw.as_ref().trim();
        if t.is_empty() {
            return Err(DomainError::EmptyName);
        }
        Ok(Self(t.to_string()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// File-name prefix applied to every asset, e.g. `VO_Guide`. May be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetPrefix(String);

impl AssetPrefix {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, DomainError> {
        validate_file_component(raw.as_ref(), true).map(Self)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Aggregate root. Invariants: asset names are unique (so output files never collide);
/// asset order is meaningful (it maps to marker-pair order).
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    id: ProjectId,
    name: ProjectName,
    asset_prefix: AssetPrefix,
    output_dir: PathBuf,
    assets: Vec<AssetDefinition>,
}

impl Project {
    pub fn new(name: ProjectName, asset_prefix: AssetPrefix, output_dir: PathBuf) -> Self {
        Self {
            id: ProjectId::new(),
            name,
            asset_prefix,
            output_dir,
            assets: Vec::new(),
        }
    }

    /// Rehydrate from persistence. Re-checks invariants.
    pub fn restore(
        id: ProjectId,
        name: ProjectName,
        asset_prefix: AssetPrefix,
        output_dir: PathBuf,
        assets: Vec<AssetDefinition>,
    ) -> Result<Self, DomainError> {
        let mut p = Self {
            id,
            name,
            asset_prefix,
            output_dir,
            assets: Vec::new(),
        };
        for a in assets {
            p.ensure_unique_name(&a.name, None)?;
            p.assets.push(a);
        }
        Ok(p)
    }

    pub fn id(&self) -> ProjectId {
        self.id
    }
    pub fn name(&self) -> &ProjectName {
        &self.name
    }
    pub fn asset_prefix(&self) -> &AssetPrefix {
        &self.asset_prefix
    }
    pub fn output_dir(&self) -> &PathBuf {
        &self.output_dir
    }
    pub fn assets(&self) -> &[AssetDefinition] {
        &self.assets
    }

    pub fn rename(&mut self, name: ProjectName) {
        self.name = name;
    }
    pub fn set_asset_prefix(&mut self, prefix: AssetPrefix) {
        self.asset_prefix = prefix;
    }
    pub fn set_output_dir(&mut self, dir: PathBuf) {
        self.output_dir = dir;
    }

    /// Copy with a new identity (project and asset IDs regenerated) and a new name.
    pub fn duplicate(&self, new_name: ProjectName) -> Project {
        Project {
            id: ProjectId::new(),
            name: new_name,
            asset_prefix: self.asset_prefix.clone(),
            output_dir: self.output_dir.clone(),
            assets: self
                .assets
                .iter()
                .map(|a| AssetDefinition {
                    id: AssetId::new(),
                    ..a.clone()
                })
                .collect(),
        }
    }

    fn ensure_unique_name(
        &self,
        name: &AssetName,
        except: Option<AssetId>,
    ) -> Result<(), DomainError> {
        let clash = self
            .assets
            .iter()
            .any(|a| Some(a.id) != except && a.name.as_str().eq_ignore_ascii_case(name.as_str()));
        if clash {
            return Err(DomainError::DuplicateAssetName(name.as_str().to_string()));
        }
        Ok(())
    }

    fn index_of(&self, id: AssetId) -> Result<usize, DomainError> {
        self.assets
            .iter()
            .position(|a| a.id == id)
            .ok_or(DomainError::AssetNotFound)
    }

    pub fn add_asset(
        &mut self,
        name: AssetName,
        target_lufs: Lufs,
    ) -> Result<AssetId, DomainError> {
        self.ensure_unique_name(&name, None)?;
        let asset = AssetDefinition::new(name, target_lufs);
        let id = asset.id;
        self.assets.push(asset);
        Ok(id)
    }

    /// Append several assets in order (e.g. names inferred from selected markers).
    /// All-or-nothing: if any name clashes with an existing asset or with another
    /// name in `names`, nothing is added.
    pub fn add_assets_from_names(
        &mut self,
        names: impl IntoIterator<Item = AssetName>,
        target_lufs: Lufs,
    ) -> Result<Vec<AssetId>, DomainError> {
        let mut next = self.clone();
        let ids = names
            .into_iter()
            .map(|n| next.add_asset(n, target_lufs))
            .collect::<Result<Vec<_>, _>>()?;
        self.assets = next.assets;
        Ok(ids)
    }

    pub fn remove_asset(&mut self, id: AssetId) -> Result<AssetDefinition, DomainError> {
        let i = self.index_of(id)?;
        Ok(self.assets.remove(i))
    }

    pub fn rename_asset(&mut self, id: AssetId, name: AssetName) -> Result<(), DomainError> {
        self.ensure_unique_name(&name, Some(id))?;
        let i = self.index_of(id)?;
        self.assets[i].name = name;
        Ok(())
    }

    pub fn set_asset_target(&mut self, id: AssetId, target: Lufs) -> Result<(), DomainError> {
        let i = self.index_of(id)?;
        self.assets[i].target_lufs = target;
        Ok(())
    }

    /// Turn the loudness gain on or off for one asset.
    pub fn set_asset_normalise(&mut self, id: AssetId, normalise: bool) -> Result<(), DomainError> {
        let i = self.index_of(id)?;
        self.assets[i].normalise = normalise;
        Ok(())
    }

    /// Turn the loudness gain on or off for every asset.
    pub fn set_all_normalise(&mut self, normalise: bool) {
        for a in &mut self.assets {
            a.normalise = normalise;
        }
    }

    /// Assets whose loudness gain is on.
    pub fn normalised_count(&self) -> usize {
        self.assets.iter().filter(|a| a.normalise).count()
    }

    /// Move an asset to `to_index` (changes which marker pair it receives).
    pub fn move_asset(&mut self, id: AssetId, to_index: usize) -> Result<(), DomainError> {
        if to_index >= self.assets.len() {
            return Err(DomainError::AssetIndexOutOfRange(to_index));
        }
        let from = self.index_of(id)?;
        let a = self.assets.remove(from);
        self.assets.insert(to_index, a);
        Ok(())
    }

    /// `<prefix>_<asset name>.wav`; the separator is skipped when the prefix is empty
    /// or already ends in `_`, `-`, `.` or space.
    pub fn output_file_name(&self, asset: &AssetDefinition) -> String {
        let p = self.asset_prefix.as_str();
        let sep = match p.chars().last() {
            None => "",
            Some('_' | '-' | '.' | ' ') => "",
            Some(_) => "_",
        };
        format!("{p}{sep}{}.wav", asset.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Project {
        Project::new(
            ProjectName::new("Guide VO").unwrap(),
            AssetPrefix::new("VO_Guide").unwrap(),
            "/out".into(),
        )
    }
    fn n(s: &str) -> AssetName {
        AssetName::new(s).unwrap()
    }
    fn l(v: f64) -> Lufs {
        Lufs::new(v).unwrap()
    }

    #[test]
    fn duplicate_gets_new_identity_same_content() {
        let mut a = p();
        a.add_asset(n("Attack"), l(-16.0)).unwrap();
        let b = a.duplicate(ProjectName::new("Copy").unwrap());
        assert_ne!(a.id(), b.id());
        assert_ne!(a.assets()[0].id, b.assets()[0].id);
        assert_eq!(a.assets()[0].name, b.assets()[0].name);
        assert_eq!(b.name().as_str(), "Copy");
        assert_eq!(a.asset_prefix(), b.asset_prefix());
    }

    #[test]
    fn asset_names_unique_case_insensitive() {
        let mut a = p();
        a.add_asset(n("Attack"), l(-16.0)).unwrap();
        assert!(matches!(
            a.add_asset(n("attack"), l(-16.0)),
            Err(DomainError::DuplicateAssetName(_))
        ));
    }

    #[test]
    fn add_assets_from_names_is_atomic() {
        let mut a = p();
        a.add_asset(n("Attack"), l(-16.0)).unwrap();
        let ids = a.add_assets_from_names([n("b"), n("c")], l(-18.0)).unwrap();
        assert_eq!(ids.len(), 2);
        assert_eq!(a.assets()[2].id, ids[1]);
        assert_eq!(a.assets()[1].target_lufs, l(-18.0));
        let before = a.clone();
        assert_eq!(
            a.add_assets_from_names([n("d"), n("ATTACK")], l(-16.0)),
            Err(DomainError::DuplicateAssetName("ATTACK".into()))
        );
        assert!(a.add_assets_from_names([n("e"), n("E")], l(-16.0)).is_err());
        assert_eq!(a, before);
    }

    #[test]
    fn normalise_per_asset_and_all() {
        let mut a = p();
        let x = a.add_asset(n("A"), l(-16.0)).unwrap();
        a.add_asset(n("B"), l(-16.0)).unwrap();
        assert_eq!(a.normalised_count(), 2, "new assets are normalised");
        a.set_asset_normalise(x, false).unwrap();
        assert!(!a.assets()[0].normalise);
        assert_eq!(a.assets()[0].target_lufs, l(-16.0), "target is kept");
        assert_eq!(a.normalised_count(), 1);
        a.set_all_normalise(false);
        assert_eq!(a.normalised_count(), 0);
        a.set_all_normalise(true);
        assert_eq!(a.normalised_count(), 2);
        assert_eq!(
            a.set_asset_normalise(AssetId::new(), true),
            Err(DomainError::AssetNotFound)
        );
    }

    #[test]
    fn reorder() {
        let mut a = p();
        let x = a.add_asset(n("A"), l(-16.0)).unwrap();
        a.add_asset(n("B"), l(-16.0)).unwrap();
        a.move_asset(x, 1).unwrap();
        assert_eq!(a.assets()[1].name.as_str(), "A");
        assert!(a.move_asset(x, 2).is_err());
    }

    #[test]
    fn file_names() {
        let mut a = p();
        let id = a.add_asset(n("Attack 01"), l(-16.0)).unwrap();
        let asset = a.assets()[0].clone();
        assert_eq!(a.output_file_name(&asset), "VO_Guide_Attack 01.wav");
        a.set_asset_prefix(AssetPrefix::new("VO-").unwrap());
        assert_eq!(a.output_file_name(&asset), "VO-Attack 01.wav");
        a.set_asset_prefix(AssetPrefix::new("").unwrap());
        assert_eq!(a.output_file_name(&asset), "Attack 01.wav");
        let _ = id;
    }

    #[test]
    fn rejects_bad_file_chars() {
        assert!(AssetName::new("a/b").is_err());
        assert!(AssetPrefix::new("x:y").is_err());
        assert!(AssetName::new("  ").is_err());
    }
}
