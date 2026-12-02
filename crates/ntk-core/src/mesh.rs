//! Optional file exchange boundary for an external adaptive mesher.
use super::{Quantity, SolverError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshArtifact {
    pub file: PathBuf,
    pub format: String,
    pub sha256: String,
    pub length_unit: String,
}
impl MeshArtifact {
    pub fn validate(&self) -> Result<(), SolverError> {
        if self.file.as_os_str().is_empty()
            || self.format.trim().is_empty()
            || self.length_unit.trim().is_empty()
            || self.sha256.len() != 64
            || !self.sha256.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(SolverError::Validation(
                "invalid mesh artifact identity or unit".into(),
            ));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdaptMesh {
    pub source: MeshArtifact,
    pub geometry_parameters: BTreeMap<String, Quantity>,
    pub target_size: Quantity,
    pub max_elements: u64,
}
impl AdaptMesh {
    pub fn validate(&self) -> Result<(), SolverError> {
        self.source.validate()?;
        self.target_size.validate()?;
        if self.target_size.unit != self.source.length_unit
            || self.target_size.value <= 0.0
            || self.max_elements == 0
        {
            return Err(SolverError::Validation(
                "invalid element budget or target size".into(),
            ));
        }
        for (name, q) in &self.geometry_parameters {
            if name.trim().is_empty() {
                return Err(SolverError::Validation(
                    "missing geometry parameter name".into(),
                ));
            }
            q.validate()?;
        }
        Ok(())
    }
}
/// Providers write a new artifact in the supplied run directory and return its digest.
/// Use the result as a profile resource so changes invalidate the existing solver cache.
pub trait MeshAdapter {
    fn adapt(&mut self, request: &AdaptMesh, run_dir: &Path) -> Result<MeshArtifact, SolverError>;
}
