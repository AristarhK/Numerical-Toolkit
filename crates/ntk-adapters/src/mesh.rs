//! Reference provider for 1-D scalar, linear elements. Coordinates and indicators travel in JSON.
use anyhow::{ensure, Context, Result};
use ntk_core::{
    mesh::{AdaptMesh, MeshAdapter, MeshArtifact},
    SolverError,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineMesh {
    nodes: Vec<f64>,
    indicators: Vec<f64>,
}
#[derive(Serialize)]
pub struct Statistics {
    pub nodes: usize,
    pub elements: usize,
    pub scalar_degrees_of_freedom: usize,
    pub min_length: f64,
    pub max_length: f64,
    pub min_max_length_ratio: f64,
}
impl LineMesh {
    fn statistics(&self) -> Result<Statistics> {
        ensure!(
            self.nodes.len() >= 2
                && self.indicators.len() == self.nodes.len() - 1
                && self.indicators.iter().all(|e| e.is_finite() && *e >= 0.),
            "expected a nonnegative indicator per element"
        );
        let mut min_length = f64::INFINITY;
        let mut max_length: f64 = 0.;
        for w in self.nodes.windows(2) {
            let h = w[1] - w[0];
            ensure!(
                h.is_finite() && h > 0.,
                "mesh coordinates must be finite and strictly increasing"
            );
            min_length = min_length.min(h);
            max_length = max_length.max(h);
        }
        Ok(Statistics {
            nodes: self.nodes.len(),
            elements: self.indicators.len(),
            scalar_degrees_of_freedom: self.nodes.len(),
            min_length,
            max_length,
            min_max_length_ratio: min_length / max_length,
        })
    }
}
#[derive(Serialize)]
pub struct Adapted {
    pub mesh: MeshArtifact,
    pub before: Statistics,
    pub after: Statistics,
}
pub struct LineAdapter;
impl LineAdapter {
    pub fn refine(request: &AdaptMesh, dir: &Path) -> Result<Adapted> {
        request.validate()?;
        ensure!(
            request.source.format == "ntk-line-v1" && request.geometry_parameters.is_empty(),
            "line adapter requires ntk-line-v1 with fixed geometry"
        );
        ensure!(
            request.source.file.metadata()?.len() <= 16 * 1024 * 1024
                && request.max_elements <= 1_000_000,
            "mesh exceeds file or element budget"
        );
        let data = std::fs::read(&request.source.file)?;
        let digest = format!("{:x}", Sha256::digest(&data));
        ensure!(
            digest.eq_ignore_ascii_case(&request.source.sha256),
            "mesh digest mismatch"
        );
        let source: LineMesh = serde_json::from_slice(&data)?;
        let before = source.statistics()?;
        let mut output = LineMesh {
            nodes: vec![source.nodes[0]],
            indicators: vec![],
        };
        let band = |e: f64| {
            if e > 1. {
                0.5
            } else if e < 0.25 {
                2.
            } else {
                1.
            }
        };
        let mut i = 0;
        while i < before.elements {
            let factor = band(source.indicators[i]);
            let mut j = i + 1;
            while j < before.elements && band(source.indicators[j]) == factor {
                j += 1;
            }
            let (a, b) = (source.nodes[i], source.nodes[j]);
            let h = request.target_size.value * factor;
            let count = ((b - a) / h).ceil().max(1.);
            ensure!(
                h.is_finite()
                    && h > 0.
                    && count <= (request.max_elements - output.indicators.len() as u64) as f64,
                "local size criterion exceeds element budget"
            );
            let count = count as usize;
            let indicator = source.indicators[i..j].iter().copied().fold(0., f64::max);
            for k in 1..=count {
                output.nodes.push(if k == count {
                    b
                } else {
                    a + (b - a) * (k as f64 / count as f64)
                });
                output.indicators.push(indicator);
            }
            i = j;
        }
        let after = output.statistics()?;
        let contents = serde_json::to_vec(&output)?;
        let sha256 = format!("{:x}", Sha256::digest(&contents));
        let file = dir.join(format!("line-{sha256}.json"));
        if file.try_exists()? {
            ensure!(
                std::fs::read(&file)? == contents,
                "existing mesh has wrong digest"
            );
        } else {
            ntk_runtime::atomic_write(&file, &contents).context("writing adapted mesh")?;
        }
        Ok(Adapted {
            mesh: MeshArtifact {
                file,
                format: "ntk-line-v1".into(),
                length_unit: request.source.length_unit.clone(),
                sha256,
            },
            before,
            after,
        })
    }
}
impl MeshAdapter for LineAdapter {
    fn adapt(&mut self, request: &AdaptMesh, run_dir: &Path) -> Result<MeshArtifact, SolverError> {
        Self::refine(request, run_dir)
            .map(|r| r.mesh)
            .map_err(|e| SolverError::Validation(format!("{e:#}")))
    }
}
