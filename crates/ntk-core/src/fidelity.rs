//! Solver-independent numerical settings. Profile bindings assign model parameter names and units.
use crate::{Quantity, SolverError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FidelityLevel {
    pub name: String,
    pub settings: BTreeMap<String, Quantity>,
    pub expected_seconds: Option<f64>,
}
impl FidelityLevel {
    pub fn validate(&self) -> Result<(), SolverError> {
        if self.name.trim().is_empty()
            || self.settings.is_empty()
            || self
                .expected_seconds
                .is_some_and(|c| !c.is_finite() || c <= 0.)
        {
            return Err(SolverError::Validation(
                "invalid fidelity level or expected cost".into(),
            ));
        }
        for (k, v) in &self.settings {
            v.validate()?;
            if k.trim().is_empty() || v.value <= 0. {
                return Err(SolverError::Validation(
                    "fidelity controls require named, positive values".into(),
                ));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub parameter: String,
    pub unit: String,
}
