use super::profile::Output;
use anyhow::{ensure, Context, Result};
use ntk_core::{ConvergenceInfo, EvaluationStatus, Quantity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireResult {
    pub status: EvaluationStatus,
    pub convergence: ConvergenceInfo,
    pub outputs: BTreeMap<String, Quantity>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
}

pub(super) fn read(
    path: &Path,
    format: &Output,
    units: &BTreeMap<String, String>,
) -> Result<WireResult> {
    use std::io::Read;
    let attrs = path
        .symlink_metadata()
        .with_context(|| format!("expected output {}", path.display()))?;
    ensure!(
        attrs.file_type().is_file(),
        "expected a regular solver output file"
    );
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 4 * 1024 * 1024,
        "solver output exceeds 4 MiB"
    );
    match format {
        Output::Json => Ok(serde_json::from_slice(&bytes).context("invalid result JSON")?),
        Output::Table {
            delimiter,
            status_column,
            convergence_column,
            columns,
        } => {
            let mut reader = csv::ReaderBuilder::new()
                .delimiter(*delimiter as u8)
                .trim(csv::Trim::All)
                .from_reader(bytes.as_slice());
            let header = reader.headers()?.clone();
            let mut records = reader.records();
            let record = records.next().context("missing output row")??;
            ensure!(records.next().is_none(), "expected exactly one output row");
            let get = |name: &str| -> Result<&str> {
                let mut matches = header.iter().enumerate().filter(|(_, key)| *key == name);
                let (i, _) = matches
                    .next()
                    .with_context(|| format!("missing column {name}"))?;
                ensure!(matches.next().is_none(), "duplicate column {name}");
                Ok(&record[i])
            };
            ensure!(
                get(status_column)? == "succeeded",
                "solver did not report succeeded"
            );
            let converged = get(convergence_column)?
                .parse::<bool>()
                .context("convergence field must be true or false")?;
            let mut outputs = BTreeMap::new();
            for (key, col) in columns {
                outputs.insert(
                    key.clone(),
                    Quantity::new(get(col)?.parse::<f64>()?, &units[key]),
                );
            }
            Ok(WireResult {
                status: EvaluationStatus::Succeeded,
                convergence: ConvergenceInfo {
                    converged,
                    residual: None,
                    iterations: None,
                },
                outputs,
                diagnostics: vec![],
            })
        }
    }
}
