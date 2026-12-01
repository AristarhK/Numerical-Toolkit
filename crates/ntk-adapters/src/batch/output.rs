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
            status_column,
            convergence_column,
            columns,
            ..
        }
        | Output::NumericTable {
            status_column,
            convergence_column,
            columns,
        } => {
            let (header, record) = if let Output::Table { delimiter, .. } = format {
                let mut reader = csv::ReaderBuilder::new()
                    .delimiter(*delimiter as u8)
                    .trim(csv::Trim::All)
                    .from_reader(bytes.as_slice());
                let header = reader.headers()?.clone();
                let mut records = reader.records();
                let row = records.next().context("missing output row")??;
                ensure!(records.next().is_none(), "expected exactly one output row");
                (header, row)
            } else {
                let mut lines = std::str::from_utf8(&bytes)?
                    .lines()
                    .filter(|l| !l.trim().is_empty());
                let header: csv::StringRecord = lines
                    .next()
                    .context("missing header")?
                    .split_whitespace()
                    .collect();
                let row: csv::StringRecord = lines
                    .next()
                    .context("missing output row")?
                    .split_whitespace()
                    .collect();
                ensure!(
                    lines.next().is_none() && header.len() == row.len(),
                    "expected one complete numeric row"
                );
                (header, row)
            };
            let get = |name: &str| -> Result<&str> {
                let mut matches = header.iter().enumerate().filter(|(_, key)| *key == name);
                let (i, _) = matches
                    .next()
                    .with_context(|| format!("missing column {name}"))?;
                ensure!(matches.next().is_none(), "duplicate column {name}");
                Ok(&record[i])
            };
            let converged = if matches!(format, Output::NumericTable { .. }) {
                ensure!(
                    get(status_column)?.parse::<f64>()? == 1.0,
                    "numeric success flag must equal one"
                );
                get(convergence_column)?.parse::<f64>()? == 1.0
            } else {
                ensure!(
                    get(status_column)? == "succeeded",
                    "solver did not report succeeded"
                );
                get(convergence_column)?
                    .parse::<bool>()
                    .context("convergence field must be true or false")?
            };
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
