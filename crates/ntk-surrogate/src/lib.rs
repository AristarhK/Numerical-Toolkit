//! Dense Gaussian process regression with fixed hyperparameters and constant trend.
#![forbid(unsafe_code)]
pub mod bayes;
use anyhow::{ensure, Context, Result};
use nalgebra::{linalg::Cholesky, DMatrix, DVector, Dyn};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Kernel {
    pub length_scales: Vec<f64>,
    pub signal_variance: f64,
    #[serde(default)]
    pub noise_variance: f64,
    /// None selects ordinary Kriging with a generalized least-squares intercept.
    pub mean: Option<f64>,
}
impl Kernel {
    fn validate(&self) -> Result<()> {
        ensure!(
            !self.length_scales.is_empty()
                && self.length_scales.iter().all(|x| x.is_finite() && *x > 0.0),
            "positive finite length scale required for every coordinate"
        );
        ensure!(
            self.signal_variance.is_finite()
                && self.signal_variance > 0.0
                && self.noise_variance.is_finite()
                && self.noise_variance >= 0.0
                && (self.signal_variance + self.noise_variance).is_finite(),
            "invalid signal/noise variances"
        );
        ensure!(self.mean.is_none_or(f64::is_finite), "mean must be finite");
        Ok(())
    }
    fn covariance(&self, a: &[f64], b: &[f64]) -> f64 {
        let d: f64 = a
            .iter()
            .zip(b)
            .zip(&self.length_scales)
            .map(|((x, y), l)| ((x - y) / l).powi(2))
            .sum();
        self.signal_variance * (-0.5 * d).exp()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub point: Vec<f64>,
    pub value: f64,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Prediction {
    pub mean: f64,
    pub std_dev: f64,
}
pub struct GaussianProcess {
    kernel: Kernel,
    points: Vec<Vec<f64>>,
    factor: Cholesky<f64, Dyn>,
    alpha: DVector<f64>,
    intercept: f64,
    trend: Option<(DVector<f64>, f64)>,
}
impl GaussianProcess {
    pub fn fit(samples: &[Sample], kernel: Kernel) -> Result<Self> {
        kernel.validate()?;
        ensure!(!samples.is_empty(), "empty training set");
        let dim = kernel.length_scales.len();
        ensure!(
            samples.iter().all(|s| s.point.len() == dim
                && s.value.is_finite()
                && s.point.iter().all(|x| x.is_finite())),
            "invalid training row or dimension"
        );
        if kernel.noise_variance == 0.0 {
            let mut locations = std::collections::BTreeSet::new();
            for s in samples {
                let key = s
                    .point
                    .iter()
                    .map(|&v| if v == 0.0 { 0 } else { v.to_bits() })
                    .collect::<Vec<_>>();
                ensure!(locations.insert(key), "duplicate noiseless training points");
            }
        }
        let n = samples.len();
        let k = DMatrix::from_fn(n, n, |i, j| {
            kernel.covariance(&samples[i].point, &samples[j].point)
                + if i == j { kernel.noise_variance } else { 0.0 }
        });
        let factor = k.cholesky().context(
            "singular covariance; check duplicate points, length scales and observation noise",
        )?;
        let y = DVector::from_iterator(n, samples.iter().map(|s| s.value));
        let (intercept, trend) = if let Some(mu) = kernel.mean {
            (mu, None)
        } else {
            let weights = factor.solve(&DVector::from_element(n, 1.0));
            let denom = weights.sum();
            ensure!(denom.is_finite() && denom > 0.0, "singular constant trend");
            (weights.dot(&y) / denom, Some((weights, denom)))
        };
        let alpha = factor.solve(&y.add_scalar(-intercept));
        ensure!(
            intercept.is_finite() && alpha.iter().all(|x| x.is_finite()),
            "nonfinite fit"
        );
        Ok(Self {
            kernel,
            points: samples.iter().map(|s| s.point.clone()).collect(),
            factor,
            alpha,
            intercept,
            trend,
        })
    }
    pub fn intercept(&self) -> f64 {
        self.intercept
    }
    /// Posterior standard deviation of the latent function (ordinary trend uncertainty included).
    pub fn predict(&self, x: &[f64]) -> Result<Prediction> {
        ensure!(
            x.len() == self.kernel.length_scales.len() && x.iter().all(|v| v.is_finite()),
            "invalid query or dimension"
        );
        let k = DVector::from_iterator(
            self.points.len(),
            self.points.iter().map(|p| self.kernel.covariance(x, p)),
        );
        let v = self.factor.solve(&k);
        let explained = k.dot(&v);
        let trend = self
            .trend
            .as_ref()
            .map_or(0.0, |(w, d)| (1.0 - w.dot(&k)).powi(2) / d);
        let variance = self.kernel.signal_variance - explained + trend;
        let tolerance = 64.0
            * self.points.len() as f64
            * f64::EPSILON
            * self.kernel.signal_variance.max(explained.abs());
        let mean = self.intercept + k.dot(&self.alpha);
        ensure!(
            variance.is_finite() && variance >= -tolerance && mean.is_finite(),
            "ill-conditioned posterior"
        );
        Ok(Prediction {
            mean,
            std_dev: variance.max(0.0).sqrt(),
        })
    }
}
