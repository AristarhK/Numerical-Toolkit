use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub struct Table {
    pub input: String,
    pub x: Vec<f64>,
    pub series: Vec<(String, Vec<f64>)>,
}
impl Table {
    fn new(headers: Vec<String>, rows: Vec<Vec<f64>>) -> Result<Self> {
        ensure!(
            headers.len() >= 2 && headers.iter().all(|h| !h.trim().is_empty()),
            "need a coordinate and at least one named function"
        );
        ensure!(
            headers.iter().collect::<BTreeSet<_>>().len() == headers.len(),
            "duplicate column name"
        );
        let mut columns = vec![Vec::with_capacity(rows.len()); headers.len()];
        for (i, row) in rows.into_iter().enumerate() {
            ensure!(
                row.len() == columns.len() && row.iter().all(|v| v.is_finite()),
                "invalid width or nonfinite value at data row {}",
                i + 1
            );
            for (dest, y) in columns.iter_mut().zip(row) {
                dest.push(y)
            }
        }
        let mut it = headers.into_iter().zip(columns);
        let (input, x) = it.next().context("missing x")?;
        Ok(Self {
            input,
            x,
            series: it.collect(),
        })
    }
}
#[derive(Deserialize)]
#[serde(untagged)]
enum JsonTable {
    Named {
        x: Vec<f64>,
        functions: BTreeMap<String, Vec<f64>>,
    },
    Rows {
        columns: Vec<String>,
        rows: Vec<Vec<f64>>,
    },
    Matrix(Vec<Vec<f64>>),
}
fn names(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| if i == 0 { "x".into() } else { format!("y{i}") })
        .collect()
}
pub fn read(raw: &str) -> Result<Table> {
    let raw = raw.trim_start_matches('\u{feff}').trim();
    ensure!(!raw.is_empty(), "empty table");
    if raw.starts_with(['[', '{']) {
        return match serde_json::from_str(raw).context("invalid JSON table")? {
            JsonTable::Named { x, functions } => Ok(Table {
                input: "x".into(),
                x,
                series: functions.into_iter().collect(),
            }),
            JsonTable::Rows { columns, rows } => Table::new(columns, rows),
            JsonTable::Matrix(rows) => Table::new(names(rows.first().map_or(0, Vec::len)), rows),
        };
    }
    let delimiter = [b'\t', b',', b';']
        .into_iter()
        .map(|d| {
            let first = csv::ReaderBuilder::new()
                .delimiter(d)
                .has_headers(false)
                .from_reader(raw.as_bytes())
                .records()
                .next();
            (first.and_then(Result::ok).map_or(0, |r| r.len()), d)
        })
        .max_by_key(|(count, _)| *count)
        .filter(|(count, _)| *count >= 2)
        .context("cannot detect table delimiter (use comma, tab or semicolon)")?
        .1;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .has_headers(false)
        .delimiter(delimiter)
        .from_reader(raw.as_bytes());
    let mut records = reader.records();
    let first = records.next().context("empty table")??;
    let parse = |r: &csv::StringRecord, line: u64| -> Result<Vec<f64>> {
        r.iter()
            .enumerate()
            .map(|(i, f)| {
                let v: f64 = f.parse().with_context(|| {
                    format!("invalid number in record {line}, column {}", i + 1)
                })?;
                ensure!(
                    v.is_finite(),
                    "nonfinite value in record {line}, column {}",
                    i + 1
                );
                Ok(v)
            })
            .collect()
    };
    let mut rows = Vec::new();
    let headers = if first.iter().all(|s| s.parse::<f64>().is_ok()) {
        rows.push(parse(&first, 1)?);
        names(first.len())
    } else {
        if first.iter().any(|s| s.parse::<f64>().is_ok()) {
            bail!("first record mixes numbers and headers");
        }
        first.iter().map(str::to_owned).collect()
    };
    for (i, r) in records.enumerate() {
        rows.push(parse(&r?, (i + 2) as u64)?);
    }
    Table::new(headers, rows)
}
pub fn unit(name: &str) -> &str {
    name.strip_suffix(']')
        .and_then(|s| s.rsplit_once('['))
        .map_or("", |(_, u)| u.trim())
}
