use anyhow::{ensure, Result};
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "basis", rename_all = "snake_case", deny_unknown_fields)]
pub enum Fit {
    Polynomial {
        degree: usize,
    },
    Chebyshev {
        degree: usize,
    },
    GaussianRbf {
        shape: f64,
        #[serde(default)]
        regularization: f64,
    },
}
/// Least squares on a scaled domain or a regularized Gaussian RBF interpolant.
pub struct Approximation {
    fit: Fit,
    centers: Vec<f64>,
    coefficients: DVector<f64>,
    domain: [f64; 2],
}
fn basis(x: f64, fit: Fit, centers: &[f64]) -> Vec<f64> {
    match fit {
        Fit::GaussianRbf { shape, .. } => centers
            .iter()
            .map(|t| (-((x - t) * shape).powi(2)).exp())
            .collect(),
        Fit::Chebyshev { degree } | Fit::Polynomial { degree } => {
            let mut v = vec![1.0];
            if degree > 0 {
                v.push(x);
            }
            for i in 2..=degree {
                v.push(if matches!(fit, Fit::Chebyshev { .. }) {
                    2.0 * x * v[i - 1] - v[i - 2]
                } else {
                    x * v[i - 1]
                });
            }
            v
        }
    }
}
impl Approximation {
    pub fn new(nodes: &[[f64; 2]], fit: Fit) -> Result<Self> {
        ensure!(
            nodes.len() >= 2 && nodes.iter().flatten().all(|x| x.is_finite()),
            "expected two or more finite data pairs"
        );
        let lo = nodes.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        let hi = nodes.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        ensure!(
            lo < hi && (hi - lo).is_finite(),
            "need a finite, nonzero data span"
        );
        let xs: Vec<_> = nodes
            .iter()
            .map(|p| 2.0 * ((p[0] - lo) / (hi - lo)) - 1.0)
            .collect();
        let cols = match fit {
            Fit::Polynomial { degree } | Fit::Chebyshev { degree } => {
                ensure!(
                    degree < nodes.len(),
                    "degree must be smaller than sample count"
                );
                degree + 1
            }
            Fit::GaussianRbf {
                shape,
                regularization,
            } => {
                ensure!(
                    shape.is_finite()
                        && shape > 0.0
                        && regularization.is_finite()
                        && regularization >= 0.0,
                    "invalid RBF shape or regularization"
                );
                nodes.len()
            }
        };
        let data: Vec<_> = xs.iter().flat_map(|x| basis(*x, fit, &xs)).collect();
        let mut matrix = DMatrix::from_row_slice(xs.len(), cols, &data);
        if let Fit::GaussianRbf { regularization, .. } = fit {
            for i in 0..cols {
                matrix[(i, i)] += regularization;
            }
        }
        let svd = matrix.svd(true, true);
        let cutoff = xs.len() as f64 * f64::EPSILON * svd.singular_values.max();
        ensure!(
            svd.rank(cutoff) == cols,
            "numerically rank-deficient fitting problem"
        );
        let ys = DVector::from_iterator(xs.len(), nodes.iter().map(|p| p[1]));
        let coefficients = svd.solve(&ys, cutoff).map_err(anyhow::Error::msg)?;
        Ok(Self {
            fit,
            centers: xs,
            coefficients,
            domain: [lo, hi],
        })
    }
    pub fn coefficients(&self) -> &[f64] {
        self.coefficients.as_slice()
    }
    pub fn centers(&self) -> &[f64] {
        &self.centers
    }
    pub fn evaluate(&self, x: f64) -> Result<f64> {
        let [lo, hi] = self.domain;
        ensure!(x >= lo && x <= hi, "query outside fitting domain");
        self.evaluate_extended(x)
    }

    /// Explicit polynomial or RBF continuation outside the training domain.
    pub fn evaluate_extended(&self, x: f64) -> Result<f64> {
        ensure!(x.is_finite(), "nonfinite query");
        let [lo, hi] = self.domain;
        let xs = basis(2.0 * ((x - lo) / (hi - lo)) - 1.0, self.fit, &self.centers);
        let y = xs
            .iter()
            .zip(&self.coefficients)
            .map(|(a, b)| a * b)
            .sum::<f64>();
        ensure!(y.is_finite(), "nonfinite fitted value");
        Ok(y)
    }
}
