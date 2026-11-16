use crate::{error::DomainError, loudness::Lufs};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AssetId(Uuid);

impl AssetId {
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

impl Default for AssetId {
    fn default() -> Self {
        Self::new()
    }
}

/// Characters rejected in anything that ends up in a file name (Windows is the strictest).
pub(crate) const FORBIDDEN_FILE_CHARS: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

pub(crate) fn validate_file_component(raw: &str, allow_empty: bool) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() && !allow_empty {
        return Err(DomainError::EmptyName);
    }
    if trimmed
        .chars()
        .any(|c| FORBIDDEN_FILE_CHARS.contains(&c) || c.is_control())
    {
        return Err(DomainError::InvalidFileNameChars(trimmed.to_string()));
    }
    Ok(trimmed.to_string())
}

/// Asset name; becomes part of the output file name, so it must be file-system safe.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssetName(String);

impl AssetName {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, DomainError> {
        validate_file_component(raw.as_ref(), false).map(Self)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One asset to be cut from the source WAV. Its position in the project's
/// ordered asset list determines which in/out marker pair it receives.
#[derive(Debug, Clone, PartialEq)]
pub struct AssetDefinition {
    pub id: AssetId,
    pub name: AssetName,
    pub target_lufs: Lufs,
    /// Apply the loudness gain that brings the slice to `target_lufs`. When false the
    /// slice is written exactly as recorded and `target_lufs` is kept but not used.
    pub normalise: bool,
}

impl AssetDefinition {
    /// New assets are normalised to their target.
    pub fn new(name: AssetName, target_lufs: Lufs) -> Self {
        Self {
            id: AssetId::new(),
            name,
            target_lufs,
            normalise: true,
        }
    }
}
