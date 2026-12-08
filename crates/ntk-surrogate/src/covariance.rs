//! Positive semidefinite correlation functions on ARD-scaled inputs.
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Covariance {
    #[default]
    Rbf,
    Matern12,
    Linear,
    WhiteNoise,
    Matern32,
    Matern52,
    RationalQuadratic {
        alpha: f64,
    },
    Polynomial {
        degree: u8,
        bias: f64,
    },
    Periodic {
        period: f64,
    },
    Sum {
        weight: f64,
        left: Box<Self>,
        right: Box<Self>,
    },
    Amplitude {
        factor: f64,
        inner: Box<Self>,
    },
    Rescaled {
        scale: f64,
        inner: Box<Self>,
    },
    Product {
        left: Box<Self>,
        right: Box<Self>,
    },
}
impl Covariance {
    pub(crate) fn validate(&self) -> Result<()> {
        match self {
            Self::Sum {
                weight,
                left,
                right,
            } => {
                ensure!((0.0..=1.0).contains(weight), "invalid covariance weight");
                left.validate()?;
                right.validate()?;
            }
            Self::Amplitude { factor, inner } => {
                ensure!(
                    factor.is_finite() && *factor >= 0.,
                    "invalid covariance amplitude"
                );
                inner.validate()?;
            }
            Self::Rescaled { scale, inner } => {
                ensure!(scale.is_finite() && *scale > 0.0, "invalid scale");
                inner.validate()?;
            }
            Self::Product { left, right } => {
                left.validate()?;
                right.validate()?;
            }
            Self::RationalQuadratic { alpha } => {
                ensure!(alpha.is_finite() && *alpha > 0.0, "invalid alpha")
            }
            Self::Polynomial { degree, bias } => ensure!(
                *degree > 0 && bias.is_finite() && *bias >= 0.0,
                "invalid polynomial"
            ),
            Self::Periodic { period } => {
                ensure!(period.is_finite() && *period > 0.0, "invalid period")
            }
            _ => {}
        }
        Ok(())
    }
    pub(crate) fn eval(&self, a: &[f64], b: &[f64], scales: &[f64]) -> f64 {
        let coords = || a.iter().zip(b).zip(scales);
        let d2 = || {
            coords()
                .map(|((x, y), l)| ((x - y) / l).powi(2))
                .sum::<f64>()
        };
        match self {
            Self::Rbf => (-0.5 * d2()).exp(),
            Self::Matern12 => (-d2().sqrt()).exp(),
            Self::WhiteNoise => f64::from(a == b),
            Self::Linear => coords().map(|((x, y), l)| (x / l) * (y / l)).sum(),
            Self::Matern32 => {
                let r = (3.0 * d2()).sqrt();
                if r.is_infinite() {
                    0.
                } else {
                    (1.0 + r) * (-r).exp()
                }
            }
            Self::Matern52 => {
                let r = (5.0 * d2()).sqrt();
                if r > 750. {
                    0.
                } else {
                    (1.0 + r + r * r / 3.0) * (-r).exp()
                }
            }
            Self::RationalQuadratic { alpha } => (1.0 + d2() / (2.0 * alpha)).powf(-alpha),
            Self::Polynomial { degree, bias } => (bias
                + coords().map(|((x, y), l)| (x / l) * (y / l)).sum::<f64>())
            .powi((*degree).into()),
            Self::Periodic { period } => (-2.0
                * coords()
                    .map(|((x, y), l)| {
                        ((std::f64::consts::PI * (x - y) / period).sin() / l).powi(2)
                    })
                    .sum::<f64>())
            .exp(),
            Self::Sum {
                weight,
                left,
                right,
            } => weight * left.eval(a, b, scales) + (1.0 - weight) * right.eval(a, b, scales),
            Self::Amplitude { factor, inner } => factor * inner.eval(a, b, scales),
            Self::Rescaled { scale, inner } => {
                inner.eval(a, b, &scales.iter().map(|l| l * scale).collect::<Vec<_>>())
            }
            Self::Product { left, right } => left.eval(a, b, scales) * right.eval(a, b, scales),
        }
    }
}
