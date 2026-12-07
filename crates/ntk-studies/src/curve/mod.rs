//! Scalar functions of one physical coordinate. CLI, SDK and GUI share this study.
mod model;
use anyhow::{ensure, Context, Result};
use model::{fit, METHODS};
pub use model::{Algorithm, Formula};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Constraints {
    pub positive: bool,
    pub log_y: bool,
    pub monotone: bool,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}
impl Constraints {
    fn transform(&self, y: f64) -> Result<f64> {
        ensure!(
            y.is_finite() && self.lower.is_none_or(|a| y >= a) && self.upper.is_none_or(|b| y <= b),
            "observation violates the declared bounds"
        );
        if self.log_y || self.positive {
            ensure!(y > 0., "log response requires positive observations");
            Ok(y.ln())
        } else {
            Ok(y)
        }
    }
    pub fn restore(&self, v: f64) -> Result<f64> {
        let y = if self.log_y || self.positive {
            v.exp()
        } else {
            v
        };
        ensure!(
            y.is_finite() && (!(self.positive || self.log_y) || y > 0.),
            "response transform exceeds numeric range"
        );
        Ok(y.max(self.lower.unwrap_or(f64::NEG_INFINITY))
            .min(self.upper.unwrap_or(f64::INFINITY)))
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Function {
    pub version: u32,
    pub method: Algorithm,
    pub domain: [f64; 2],
    pub constraints: Constraints,
    pub formula: Formula,
}
impl Function {
    pub fn evaluate(&self, x: f64) -> Result<f64> {
        ensure!(self.version == 1, "unsupported curve model version");
        self.constraints.restore(self.formula.evaluate(x)?)
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub x: Vec<f64>,
    pub functions: BTreeMap<String, Vec<f64>>,
    #[serde(default)]
    pub method: Algorithm,
    #[serde(default)]
    pub at: Vec<f64>,
    pub range: Option<[f64; 2]>,
    #[serde(default = "samples")]
    pub samples: usize,
    #[serde(default)]
    pub constraints: Constraints,
    #[serde(default = "budget")]
    pub dense_budget: u64,
    #[serde(default)]
    pub x_unit: String,
    #[serde(default)]
    pub units: BTreeMap<String, String>,
}
pub fn samples() -> usize {
    201
}
pub fn budget() -> u64 {
    500_000_000
}
#[derive(Debug, Serialize)]
pub struct Score {
    pub method: Algorithm,
    pub count: usize,
    pub rmse: f64,
    pub mae: f64,
    pub max_error: f64,
}
#[derive(Debug, Serialize)]
pub struct Point {
    pub x: f64,
    pub value: f64,
    pub extrapolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nominal_latent_95: Option<[f64; 2]>,
}
#[derive(Debug, Serialize)]
pub struct Curve {
    pub unit: String,
    pub training: Vec<[f64; 2]>,
    pub model: Function,
    pub scores: Vec<Score>,
    pub skipped: Vec<String>,
    pub cv_residuals: Vec<[f64; 2]>,
    pub corrections: usize,
    #[serde(skip)]
    pub fit_time: std::time::Duration,
    #[serde(skip)]
    pub prediction_time: std::time::Duration,
    pub predictions: Vec<Point>,
    pub table: Vec<Point>,
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub x_unit: String,
    pub functions: BTreeMap<String, Curve>,
    pub warnings: Vec<String>,
}

// Conservative operation estimates, in cubic-work units, limit dense comparisons.
// Classical tridiagonal and fixed-degree methods do not allocate n-by-n arrays.
fn work(method: Algorithm, n: usize) -> u64 {
    let factor = match method {
        Algorithm::Gp => 40,
        Algorithm::Rbf => 4,
        Algorithm::Hgp => 10,
        Algorithm::Ahgp => 360,
        _ => 0,
    };
    (n as u64).saturating_pow(3).saturating_mul(factor)
}
type Validation = (Score, Vec<[f64; 2]>);
fn validate(
    nodes: &[[f64; 2]],
    method: Algorithm,
    c: &Constraints,
    cancel: &AtomicBool,
) -> Result<Validation> {
    // Keep endpoints in training so the selector scores interpolation. All interior
    // coordinates appear once in a test fold, including irregular grids.
    ensure!(nodes.len() >= 3, "no independent interior observations");
    let k = 4.min(nodes.len() - 2);
    let mut residuals = Vec::new();
    for fold in 0..k {
        let is_test = |i: usize| i > 0 && i + 1 < nodes.len() && (i - 1) % k == fold;
        let train: Vec<_> = nodes
            .iter()
            .enumerate()
            .filter(|(i, _)| !is_test(*i))
            .map(|(_, r)| *r)
            .collect();
        let model = fit(&train, method, cancel)?;
        for (i, &[x, y]) in nodes.iter().enumerate().filter(|(i, _)| is_test(*i)) {
            let e = c.restore(model.predict(x)?.0)? - c.restore(y)?;
            ensure!(e.is_finite(), "validation error outside range at row {i}");
            residuals.push([x, e]);
        }
    }
    residuals.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let n = residuals.len() as f64;
    let max = residuals.iter().map(|r| r[1].abs()).fold(0., f64::max);
    let rmse = if max == 0. {
        0.
    } else {
        max * (residuals
            .iter()
            .map(|r| (r[1] / max).powi(2) / n)
            .sum::<f64>())
        .sqrt()
    };
    Ok((
        Score {
            method,
            count: residuals.len(),
            rmse,
            mae: residuals.iter().map(|r| r[1].abs() / n).sum(),
            max_error: max,
        },
        residuals,
    ))
}
impl Job {
    pub fn run(&self, cancel: &AtomicBool) -> Result<Report> {
        ensure!(
            self.x.len() >= 2 && self.x.iter().all(|v| v.is_finite()),
            "need two or more finite coordinates"
        );
        ensure!(
            !self.functions.is_empty() && self.functions.keys().all(|s| !s.trim().is_empty()),
            "missing function name or values"
        );
        ensure!(
            self.units.keys().all(|s| self.functions.contains_key(s)),
            "units refer to unknown functions"
        );
        ensure!(
            (2..=1_000_000).contains(&self.samples) && self.at.iter().all(|x| x.is_finite()),
            "invalid query or sample count"
        );
        let mut order: Vec<_> = (0..self.x.len()).collect();
        order.sort_by(|a, b| self.x[*a].total_cmp(&self.x[*b]));
        let domain = [self.x[order[0]], self.x[*order.last().unwrap()]];
        ensure!(
            domain[0] < domain[1] && (domain[1] - domain[0]).is_finite(),
            "need a finite, nonzero coordinate span"
        );
        let range = self.range.unwrap_or(domain);
        ensure!(
            range[0] < range[1] && (range[1] - range[0]).is_finite(),
            "invalid plot range"
        );
        let mut functions = BTreeMap::new();
        let mut warnings = vec![];
        if range[0] < domain[0]
            || range[1] > domain[1]
            || self.at.iter().any(|x| *x < domain[0] || *x > domain[1])
        {
            warnings.push("Queries outside the training domain are extrapolations.".into());
        }
        for (name, values) in &self.functions {
            ensure!(
                values.len() == self.x.len(),
                "wrong number of observations for {name}"
            );
            let mut training: Vec<[f64; 2]> = Vec::new();
            let mut nodes = Vec::new();
            for &i in &order {
                let x = self.x[i];
                let y = values[i];
                let transformed = self.constraints.transform(y)?;
                if training.last().is_some_and(|p| p[0] == x) {
                    ensure!(
                        training.last().unwrap()[1] == y,
                        "conflicting observations for {name} at x={x}"
                    );
                    continue;
                }
                training.push([x, y]);
                nodes.push([x, transformed]);
            }
            if self.constraints.monotone {
                ensure!(
                    training.windows(2).all(|p| p[0][1] <= p[1][1])
                        || training.windows(2).all(|p| p[0][1] >= p[1][1]),
                    "observations are not monotone"
                );
            }
            let fit_start = std::time::Instant::now();
            let candidates = if self.method == Algorithm::Auto {
                METHODS.to_vec()
            } else {
                vec![self.method]
            };
            let mut selected = None;
            let mut best = f64::INFINITY;
            let mut scores = vec![];
            let mut skipped = vec![];
            let mut residuals = vec![];
            for m in candidates {
                ensure!(!cancel.load(Ordering::Relaxed), "fit cancelled");
                if self.constraints.monotone && !matches!(m, Algorithm::Linear | Algorithm::Pchip) {
                    skipped.push(format!("{m:?}: monotonicity requires linear or PCHIP"));
                    continue;
                }
                if work(m, nodes.len()).saturating_mul(5) > self.dense_budget {
                    skipped.push(format!("{m:?}: estimated dense work exceeds budget"));
                    continue;
                }
                if nodes.len() == 2 {
                    selected = Some(m);
                    break;
                }
                match validate(&nodes, m, &self.constraints, cancel) {
                    Ok((score, errors)) => {
                        // Prefer the earlier, cheaper candidate on a numerical tie.
                        let scale = training.iter().map(|r| r[1].abs()).fold(0., f64::max);
                        if score.rmse + 32. * f64::EPSILON * scale < best {
                            best = score.rmse;
                            selected = Some(m);
                            residuals = errors;
                        }
                        scores.push(score);
                    }
                    Err(e) => {
                        skipped.push(format!("{m:?}: {e}"));
                        if self.method != Algorithm::Auto {
                            selected = Some(m);
                        }
                    }
                }
            }
            let method =
                selected.with_context(|| format!("no eligible method for {name}: {skipped:?}"))?;
            let model = fit(&nodes, method, cancel)?;
            if scores.is_empty() {
                warnings.push(format!(
                    "{name}: insufficient independent validation data; inspect the measurements."
                ));
            }
            let fit_time = fit_start.elapsed();
            let prediction_start = std::time::Instant::now();
            let point = |x: f64| -> Result<Point> {
                let (mu, sd) = model.predict(x)?;
                let c = &self.constraints;
                let nominal_latent_95 = sd
                    .map(|s| -> Result<_> {
                        Ok([
                            c.restore(mu - 1.95996398454 * s)?,
                            c.restore(mu + 1.95996398454 * s)?,
                        ])
                    })
                    .transpose()?;
                Ok(Point {
                    x,
                    value: c.restore(mu)?,
                    extrapolated: x < domain[0] || x > domain[1],
                    nominal_latent_95,
                })
            };
            let predictions = self.at.iter().copied().map(point).collect::<Result<_>>()?;
            let table = (0..self.samples)
                .map(|i| {
                    ensure!(!cancel.load(Ordering::Relaxed), "fit cancelled");
                    point(if i + 1 == self.samples {
                        range[1]
                    } else {
                        range[0] + (range[1] - range[0]) * ((i as f64) / (self.samples - 1) as f64)
                    })
                })
                .collect::<Result<_>>()?;
            let prediction_time = prediction_start.elapsed();
            let corrections = model.corrections();
            let model = Function {
                version: 1,
                method,
                domain,
                constraints: self.constraints.clone(),
                formula: model.into_formula(),
            };
            functions.insert(
                name.clone(),
                Curve {
                    unit: self.units.get(name).cloned().unwrap_or_default(),
                    training,
                    model,
                    scores,
                    skipped,
                    cv_residuals: residuals,
                    corrections,
                    fit_time,
                    prediction_time,
                    predictions,
                    table,
                },
            );
        }
        Ok(Report {
            x_unit: self.x_unit.clone(),
            functions,
            warnings,
        })
    }
}
