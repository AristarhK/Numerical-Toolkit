//! Fitted posterior means. These coefficients can be evaluated without a factorization or refit.
use crate::{normalized::Scale, Covariance, GaussianProcess, Trend};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expression {
    Gp {
        scale: Scale,
        shape: Covariance,
        lengths: Vec<f64>,
        signal: f64,
        centers: Vec<Vec<f64>>,
        alpha: Vec<f64>,
        trend: Trend,
        beta: Vec<f64>,
    },
    Sum {
        left: Box<Self>,
        right: Box<Self>,
        left_weight: f64,
        right_weight: f64,
    },
    Local {
        left: Box<Self>,
        right: Box<Self>,
        scale: Scale,
        axis: usize,
        cut: f64,
        half_width: f64,
    },
}

pub(crate) fn right_weight(z: f64, cut: f64, half_width: f64) -> f64 {
    if half_width == 0.0 {
        return f64::from(z > cut);
    }
    let t = (0.5 + (z - cut) / (2.0 * half_width)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl GaussianProcess {
    pub fn expression(&self, scale: Scale) -> Expression {
        let (trend, beta) = self.regression.as_ref().map_or_else(
            || (Trend::Constant, vec![self.kernel.mean.unwrap_or_default()]),
            |r| (self.trend, r.beta.iter().copied().collect()),
        );
        Expression::Gp {
            scale,
            shape: self.shape.clone(),
            lengths: self.kernel.length_scales.clone(),
            signal: self.kernel.signal_variance,
            centers: self.samples.iter().map(|s| s.point.clone()).collect(),
            alpha: self.alpha.iter().copied().collect(),
            trend,
            beta,
        }
    }
}

impl Expression {
    pub fn evaluate(&self, point: &[f64]) -> Result<f64> {
        let y = match self {
            Self::Gp {
                scale,
                shape,
                lengths,
                signal,
                centers,
                alpha,
                trend,
                beta,
            } => {
                let x = scale.point(point)?;
                let h = trend.basis(&x);
                ensure!(
                    h.len() == beta.len()
                        && x.len() == lengths.len()
                        && centers.len() == alpha.len()
                        && centers.iter().all(|c| c.len() == x.len()),
                    "invalid GP expression dimensions"
                );
                let mu = h.iter().zip(beta).map(|(h, b)| h * b).sum::<f64>();
                let update = centers
                    .iter()
                    .zip(alpha)
                    .map(|(c, a)| a * signal * shape.eval(&x, c, lengths))
                    .sum::<f64>();
                scale
                    .response_scale
                    .mul_add(mu + update, scale.response_mean)
            }
            Self::Sum {
                left,
                right,
                left_weight,
                right_weight,
            } => left_weight * left.evaluate(point)? + right_weight * right.evaluate(point)?,
            Self::Local {
                left,
                right,
                scale,
                axis,
                cut,
                half_width,
            } => {
                let x = scale.point(point)?;
                let z = x
                    .get(*axis)
                    .ok_or_else(|| anyhow::anyhow!("invalid local axis"))?;
                let w = right_weight(*z, *cut, *half_width);
                if w == 0.0 {
                    left.evaluate(point)?
                } else if w == 1.0 {
                    right.evaluate(point)?
                } else {
                    (1.0 - w) * left.evaluate(point)? + w * right.evaluate(point)?
                }
            }
        };
        ensure!(y.is_finite(), "nonfinite posterior mean");
        Ok(y)
    }
}
