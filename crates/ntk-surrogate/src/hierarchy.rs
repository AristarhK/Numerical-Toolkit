//! Model selection uses only training-fold errors. Calibration data are supplied separately.
use crate::{
    normalized::{Fitted, Scale},
    Covariance, Prediction, Sample, Trend,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Global,
    Optimized,
    Composite,
    Residual,
    Multiscale,
    Local,
    Ensemble,
    Multifidelity,
}
const STANDARD: [Method; 7] = [
    Method::Global,
    Method::Optimized,
    Method::Composite,
    Method::Residual,
    Method::Multiscale,
    Method::Local,
    Method::Ensemble,
];
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub methods: Vec<Method>,
    pub shape: Covariance,
    pub trend: Trend,
    pub folds: usize,
    pub max_depth: usize,
    pub min_improvement: f64,
    pub eta: f64,
    pub rho: f64,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            methods: STANDARD.to_vec(),
            shape: Covariance::Rbf,
            trend: Trend::Constant,
            folds: 4,
            max_depth: 2,
            min_improvement: 0.01,
            eta: 0.7,
            rho: 1.0,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Choice {
    pub method: Method,
    pub corrections: usize,
}
#[derive(Serialize)]
pub struct Score {
    pub choice: Choice,
    pub rmse: f64,
    pub mae: f64,
}
enum Model {
    Single(Box<Fitted>),
    Add {
        base: Box<Model>,
        correction: Box<Fitted>,
        eta: f64,
    },
    Local {
        scale: Scale,
        axis: usize,
        cut: f64,
        left: Box<Fitted>,
        right: Box<Fitted>,
    },
    Mix {
        a: Box<Model>,
        b: Box<Model>,
        weight: f64,
    },
}
impl Model {
    fn predict(&self, x: &[f64]) -> Result<Prediction> {
        match self {
            Self::Single(g) => g.predict(x),
            Self::Add {
                base,
                correction,
                eta,
            } => {
                let a = base.predict(x)?;
                let b = correction.predict(x)?;
                // Conservative scale for dependent errors; calibrated separately.
                Ok(Prediction {
                    mean: a.mean + eta * b.mean,
                    std_dev: a.std_dev + eta.abs() * b.std_dev,
                })
            }
            Self::Local {
                scale,
                axis,
                cut,
                left,
                right,
            } => {
                if scale.point(x)?[*axis] <= *cut {
                    left.predict(x)
                } else {
                    right.predict(x)
                }
            }
            Self::Mix { a, b, weight } => {
                let a = a.predict(x)?;
                let b = b.predict(x)?;
                let w = *weight;
                let mean = w * a.mean + (1.0 - w) * b.mean;
                let var = w * (a.std_dev.powi(2) + (a.mean - mean).powi(2))
                    + (1.0 - w) * (b.std_dev.powi(2) + (b.mean - mean).powi(2));
                Ok(Prediction {
                    mean,
                    std_dev: var.sqrt(),
                })
            }
        }
    }
}
fn fold(rows: &[Sample], i: usize, k: usize) -> Vec<Sample> {
    rows.iter()
        .enumerate()
        .filter(|(j, _)| j % k != i)
        .map(|(_, r)| r.clone())
        .collect()
}
fn oof(
    rows: &[Sample],
    folds: usize,
    mut fit: impl FnMut(&[Sample]) -> Result<Model>,
) -> Result<Vec<f64>> {
    let k = folds.min(rows.len());
    ensure!(k >= 2, "need independent residuals");
    let mut out = vec![0.0; rows.len()];
    for i in 0..k {
        let model = fit(&fold(rows, i, k))?;
        for j in (i..rows.len()).step_by(k) {
            out[j] = model.predict(&rows[j].point)?.mean;
        }
    }
    Ok(out)
}
fn fit(rows: &[Sample], low: &[Sample], c: Choice, o: &Options) -> Result<Model> {
    let single = |rows: &[Sample], shape: &Covariance, length, tune| {
        Ok(Model::Single(Box::new(Fitted::fit(
            rows, shape, o.trend, tune, length,
        )?)))
    };
    let basic = |rows: &[Sample]| single(rows, &o.shape, 0.4, false);
    match c.method {
        Method::Global => basic(rows),
        Method::Optimized => single(rows, &o.shape, 0.4, true),
        Method::Composite => single(
            rows,
            &Covariance::Sum {
                weight: 0.5,
                left: Box::new(o.shape.clone()),
                right: Box::new(Covariance::Rescaled {
                    scale: 0.25,
                    inner: Box::new(o.shape.clone()),
                }),
            },
            0.4,
            false,
        ),
        Method::Residual | Method::Multiscale => {
            if c.corrections == 0 {
                return basic(rows);
            }
            let prev = Choice {
                corrections: c.corrections - 1,
                ..c
            };
            let preds = oof(rows, o.folds, |r| fit(r, low, prev, o))?;
            let residuals = residuals(rows, &preds, 1.0);
            let length = if c.method == Method::Residual {
                0.4
            } else {
                0.4 / 2f64.powi(c.corrections as i32)
            };
            Ok(Model::Add {
                base: Box::new(fit(rows, low, prev, o)?),
                correction: Box::new(Fitted::fit(&residuals, &o.shape, o.trend, false, length)?),
                eta: o.eta,
            })
        }
        Method::Local => {
            ensure!(
                rows.len() >= 4,
                "local experts require at least four training points"
            );
            let scale = Scale::fit(rows)?;
            // Split the coordinate with the greatest normalized population variance.
            let xs = rows
                .iter()
                .map(|s| scale.point(&s.point))
                .collect::<Result<Vec<_>>>()?;
            let axis = (0..scale.width.len())
                .max_by(|&a, &b| {
                    let variance = |j: usize| {
                        let m = xs.iter().map(|x| x[j]).sum::<f64>() / xs.len() as f64;
                        xs.iter().map(|x| (x[j] - m).powi(2)).sum::<f64>()
                    };
                    variance(a).total_cmp(&variance(b))
                })
                .unwrap();
            let mut values: Vec<_> = xs.iter().map(|x| x[axis]).collect();
            values.sort_by(f64::total_cmp);
            let mid = values.len() / 2;
            let cut = (values[mid - 1] + values[mid]) * 0.5;
            let (left, right): (Vec<_>, Vec<_>) = rows
                .iter()
                .cloned()
                .partition(|s| (s.point[axis] - scale.origin[axis]) / scale.width[axis] <= cut);
            ensure!(
                left.len() >= 2 && right.len() >= 2,
                "degenerate local partition"
            );
            Ok(Model::Local {
                left: Box::new(Fitted::fit(&left, &o.shape, o.trend, false, 0.4)?),
                right: Box::new(Fitted::fit(&right, &o.shape, o.trend, false, 0.4)?),
                scale,
                axis,
                cut,
            })
        }
        Method::Ensemble => {
            let second = |r: &[Sample]| single(r, &Covariance::Matern32, 0.2, false);
            let a = oof(rows, o.folds, basic)?;
            let b = oof(rows, o.folds, second)?;
            let dot = a
                .iter()
                .zip(&b)
                .zip(rows)
                .map(|((a, b), s)| (a - b) * (s.value - b))
                .sum::<f64>();
            let norm = a.iter().zip(&b).map(|(a, b)| (a - b).powi(2)).sum::<f64>();
            let weight = if norm > 0.0 {
                (dot / norm).clamp(0.0, 1.0)
            } else {
                0.5
            };
            Ok(Model::Mix {
                a: Box::new(basic(rows)?),
                b: Box::new(second(rows)?),
                weight,
            })
        }
        Method::Multifidelity => {
            let mut scaled = low.to_vec();
            for s in &mut scaled {
                s.value *= o.rho;
            }
            let base = basic(&scaled)?;
            let preds = rows
                .iter()
                .map(|s| base.predict(&s.point).map(|p| p.mean))
                .collect::<Result<Vec<_>>>()?;
            let correction =
                Fitted::fit(&residuals(rows, &preds, 1.0), &o.shape, o.trend, false, 0.4)?;
            Ok(Model::Add {
                base: Box::new(base),
                correction: Box::new(correction),
                eta: 1.0,
            })
        }
    }
}
fn residuals(rows: &[Sample], means: &[f64], factor: f64) -> Vec<Sample> {
    rows.iter()
        .zip(means)
        .map(|(s, m)| Sample {
            point: s.point.clone(),
            value: s.value - factor * m,
        })
        .collect()
}
fn location(s: &Sample) -> Vec<u64> {
    s.point
        .iter()
        .map(|&x| if x == 0.0 { 0 } else { x.to_bits() })
        .collect()
}
pub struct Hierarchy {
    model: Model,
    pub selected: Choice,
    pub scores: Vec<Score>,
    pub skipped: Vec<String>,
    pub cv_rmse: f64,
}
impl Hierarchy {
    pub fn fit(
        rows: &[Sample],
        low: &[Sample],
        o: &Options,
        check: impl Fn() -> Result<()>,
    ) -> Result<Self> {
        Scale::fit(rows)?;
        ensure!(
            rows.len() >= 3
                && o.folds >= 2
                && o.max_depth <= 3
                && (0.0..1.0).contains(&o.min_improvement)
                && o.eta > 0.0
                && o.eta <= 1.0
                && o.rho.is_finite(),
            "invalid hierarchy options or training set"
        );
        ensure!(
            rows.iter().map(location).collect::<BTreeSet<_>>().len() == rows.len(),
            "duplicate locations would leak across folds; group replicates first"
        );
        o.shape.validate()?;
        let mut scores = vec![];
        let mut best = f64::INFINITY;
        let mut chosen = None;
        let mut skipped = vec![];
        for &method in &o.methods {
            let layered = matches!(method, Method::Residual | Method::Multiscale);
            let mut prev = f64::INFINITY;
            for depth in 0..=if layered { o.max_depth } else { 0 } {
                check()?;
                let choice = Choice {
                    method,
                    corrections: depth,
                };
                let preds = match oof(rows, o.folds, |r| {
                    check()?;
                    fit(r, low, choice, o)
                }) {
                    Ok(v) => v,
                    Err(e) => {
                        check()?;
                        skipped.push(format!("{method:?}/{depth}: {e}"));
                        break;
                    }
                };
                let errors = rows
                    .iter()
                    .zip(preds)
                    .map(|(s, p)| (s.value - p).abs())
                    .collect::<Vec<_>>();
                let rmse = (errors.iter().map(|e| e * e).sum::<f64>() / errors.len() as f64).sqrt();
                ensure!(rmse.is_finite(), "nonfinite validation error");
                scores.push(Score {
                    choice,
                    rmse,
                    mae: errors.iter().sum::<f64>() / errors.len() as f64,
                });
                if rmse >= prev * (1.0 - o.min_improvement) {
                    break;
                }
                prev = rmse;
                if rmse < best * (1.0 - o.min_improvement) {
                    best = rmse;
                    chosen = Some(choice);
                }
            }
        }
        let selected = chosen.with_context(|| format!("no feasible models: {skipped:?}"))?;
        Ok(Self {
            model: fit(rows, low, selected, o)?,
            selected,
            scores,
            skipped,
            cv_rmse: best,
        })
    }
    /// Recompute the selected architecture's out-of-fold predictions without using holdout labels.
    pub fn validation_predictions(
        &self,
        rows: &[Sample],
        low: &[Sample],
        options: &Options,
    ) -> Result<Vec<f64>> {
        oof(rows, options.folds, |fold| {
            fit(fold, low, self.selected, options)
        })
    }
    pub fn predict(&self, x: &[f64]) -> Result<Prediction> {
        self.model.predict(x)
    }
    /// Split-conformal absolute error radius for future observations, given exchangeability.
    pub fn radius(
        &self,
        training: &[Sample],
        calibration: &[Sample],
        coverage: f64,
    ) -> Result<Option<f64>> {
        ensure!(coverage > 0.0 && coverage < 1.0, "invalid coverage");
        let mut used: BTreeSet<_> = training.iter().map(location).collect();
        let mut errors = vec![];
        for s in calibration {
            ensure!(
                s.value.is_finite() && used.insert(location(s)),
                "invalid or overlapping calibration location"
            );
            errors.push((s.value - self.predict(&s.point)?.mean).abs());
        }
        let rank = ((errors.len() + 1) as f64 * coverage).ceil() as usize;
        errors.sort_by(f64::total_cmp);
        Ok(errors.get(rank - 1).copied())
    }
}
