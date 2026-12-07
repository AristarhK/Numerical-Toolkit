//! Coordinate and response scaling fitted on the current training fold only.
use crate::{Covariance, GaussianProcess, Kernel, Prediction, Sample, Trend};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scale {
    pub origin: Vec<f64>,
    pub width: Vec<f64>,
    pub response_mean: f64,
    pub response_scale: f64,
}
impl Scale {
    pub fn fit(rows: &[Sample]) -> Result<Self> {
        ensure!(
            !rows.is_empty() && !rows[0].point.is_empty(),
            "need observations with coordinates"
        );
        let d = rows[0].point.len();
        let mut lo = vec![f64::INFINITY; d];
        let mut hi = vec![f64::NEG_INFINITY; d];
        for s in rows {
            ensure!(
                s.point.len() == d && s.value.is_finite(),
                "invalid observation"
            );
            for (i, &x) in s.point.iter().enumerate() {
                ensure!(x.is_finite(), "invalid coordinate");
                lo[i] = lo[i].min(x);
                hi[i] = hi[i].max(x);
            }
        }
        let n = rows.len() as f64;
        let mean = rows.iter().map(|s| s.value / n).sum::<f64>();
        // Preserve the usual calculation for compatibility, rescaling if its squares
        // overflow or underflow. The response scale has the original physical units.
        let mut sd = (rows
            .iter()
            .map(|s| (s.value - mean).powi(2) / n)
            .sum::<f64>())
        .sqrt();
        let constant = rows.iter().all(|s| s.value == rows[0].value);
        let mut mean = if constant { rows[0].value } else { mean };
        if !constant && (!sd.is_finite() || sd <= f64::MIN_POSITIVE.sqrt()) {
            let magnitude = rows.iter().map(|s| s.value.abs()).fold(0., f64::max);
            let scaled_mean = rows.iter().map(|s| (s.value / magnitude) / n).sum::<f64>();
            mean = scaled_mean * magnitude;
            sd = rows
                .iter()
                .map(|s| (s.value / magnitude - scaled_mean).powi(2) / n)
                .sum::<f64>()
                .sqrt()
                * magnitude;
        }
        let width: Vec<_> = hi
            .iter()
            .zip(&mut lo)
            .map(|(&h, l)| {
                if h == *l {
                    return 1.0;
                }
                let span = h - *l;
                if span.is_finite() {
                    span
                } else {
                    let scale = h.abs().max(l.abs());
                    *l = 0.0;
                    scale
                }
            })
            .collect();
        ensure!(
            sd.is_finite() && width.iter().all(|w| w.is_finite()),
            "normalization overflow"
        );
        Ok(Self {
            origin: lo,
            width,
            response_mean: mean,
            response_scale: if constant || sd == 0.0 { 1.0 } else { sd },
        })
    }
    pub fn response(&self, y: f64) -> f64 {
        let delta = y - self.response_mean;
        if delta.is_finite() {
            delta / self.response_scale
        } else {
            y / self.response_scale - self.response_mean / self.response_scale
        }
    }
    pub fn point(&self, x: &[f64]) -> Result<Vec<f64>> {
        ensure!(
            x.len() == self.width.len()
                && x.len() == self.origin.len()
                && self.width.iter().all(|w| w.is_finite() && *w > 0.0)
                && x.iter().all(|v| v.is_finite()),
            "invalid query"
        );
        Ok(x.iter()
            .zip(&self.origin)
            .zip(&self.width)
            .map(|((v, l), w)| (v - l) / w)
            .collect())
    }
}
pub struct Fitted {
    gp: GaussianProcess,
    pub scale: Scale,
    pub parameters: Kernel,
}
impl Fitted {
    pub fn fit(
        rows: &[Sample],
        shape: &Covariance,
        trend: Trend,
        tune: bool,
        length: f64,
    ) -> Result<Self> {
        let scale = Scale::fit(rows)?;
        let points = rows
            .iter()
            .map(|s| {
                Ok(Sample {
                    point: scale.point(&s.point)?,
                    value: scale.response(s.value),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut parameters = Kernel {
            length_scales: vec![length; scale.width.len()],
            signal_variance: 1.0,
            noise_variance: 1e-8,
            mean: None,
        };
        let fit = |k: &Kernel| GaussianProcess::fit_with(&points, k.clone(), shape.clone(), trend);
        let mut gp = fit(&parameters)?;
        if tune {
            // Deterministic bounded coordinate search on the profile likelihood.
            for step in [4.0, 2.0, 1.4] {
                for j in 0..parameters.length_scales.len() + 2 {
                    let center = parameters.clone();
                    for ratio in [step, 1.0 / step] {
                        let mut k = center.clone();
                        let d = k.length_scales.len();
                        let (v, lo, hi) = if j < d {
                            (&mut k.length_scales[j], 0.01, 8.0)
                        } else if j == d {
                            (&mut k.signal_variance, 0.01, 100.0)
                        } else {
                            (&mut k.noise_variance, 1e-12, 0.5)
                        };
                        *v = (*v * ratio).clamp(lo, hi);
                        if let Ok(candidate) = fit(&k) {
                            if candidate.negative_log_likelihood() < gp.negative_log_likelihood() {
                                parameters = k;
                                gp = candidate;
                            }
                        }
                    }
                    if j == parameters.length_scales.len() + 1 {
                        for noise in [1e-5, 1e-3, 0.05, 0.2] {
                            let mut k = parameters.clone();
                            k.noise_variance = noise;
                            if let Ok(candidate) = fit(&k) {
                                if candidate.negative_log_likelihood()
                                    < gp.negative_log_likelihood()
                                {
                                    gp = candidate;
                                    parameters = k;
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(Self {
            gp,
            scale,
            parameters,
        })
    }
    pub fn expression(&self) -> crate::expression::Expression {
        self.gp.expression(self.scale.clone())
    }
    pub fn observation_noise(&self) -> f64 {
        self.parameters.noise_variance.sqrt() * self.scale.response_scale
    }
    pub fn diagnostics(&self) -> (f64, f64) {
        (self.gp.jitter, self.gp.pivot_ratio)
    }
    pub fn likelihood(&self) -> f64 {
        self.gp.negative_log_likelihood()
    }
    pub fn predict(&self, x: &[f64]) -> Result<Prediction> {
        let p = self.gp.predict(&self.scale.point(x)?)?;
        let mean = self
            .scale
            .response_scale
            .mul_add(p.mean, self.scale.response_mean);
        let std_dev = self.scale.response_scale * p.std_dev;
        ensure!(
            mean.is_finite() && std_dev.is_finite(),
            "prediction exceeds physical units"
        );
        Ok(Prediction { mean, std_dev })
    }
}
