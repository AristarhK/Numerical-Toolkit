//! Piecewise linear and shape-preserving cubic Hermite interpolation (PCHIP).
#![forbid(unsafe_code)]
mod fit;
use anyhow::{ensure, Result};
pub use fit::{Approximation, Fit};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Linear,
    Pchip,
    NaturalCubic,
}
pub struct Interpolant {
    nodes: Vec<[f64; 2]>,
    slopes: Option<Vec<f64>>,
}
fn endpoint(h0: f64, h1: f64, d0: f64, d1: f64) -> f64 {
    let alpha = h0 / (h0 + h1);
    let s = d0 + alpha * (d0 - d1);
    if s.signum() != d0.signum() || d0 == 0.0 {
        0.0
    } else if d0.signum() != d1.signum() && s.abs() > 3.0 * d0.abs() {
        3.0 * d0
    } else {
        s
    }
}
impl Interpolant {
    pub fn new(nodes: &[[f64; 2]], method: Method) -> Result<Self> {
        ensure!(
            nodes.len() >= 2 && nodes.iter().flatten().all(|x| x.is_finite()),
            "need at least two finite nodes"
        );
        let mut h = vec![];
        let mut d = vec![];
        for w in nodes.windows(2) {
            let span = w[1][0] - w[0][0];
            ensure!(
                span > 0.0 && span.is_finite(),
                "nodes must be strictly increasing with finite spacing"
            );
            h.push(span);
            d.push((w[1][1] - w[0][1]) / span);
        }
        let slopes = match method {
            Method::Linear => None,
            Method::NaturalCubic => Some(natural_slopes(&h, &d)?),
            Method::Pchip => {
                ensure!(
                    d.iter().all(|x| x.is_finite())
                        && h.windows(2).all(|p| (p[0] + p[1]).is_finite()),
                    "PCHIP slopes or grid spacings exceed floating-point range"
                );
                let n = d.len();
                let mut m = vec![d[0]; n + 1];
                if n > 1 {
                    m[0] = endpoint(h[0], h[1], d[0], d[1]);
                    m[n] = endpoint(h[n - 1], h[n - 2], d[n - 1], d[n - 2]);
                    for i in 1..n {
                        let (l, r) = (d[i - 1], d[i]);
                        m[i] = if l == 0.0 || r == 0.0 || l.signum() != r.signum() {
                            0.0
                        } else {
                            let weight = (1.0 + h[i] / (h[i - 1] + h[i])) / 3.0;
                            let small = l.abs().min(r.abs());
                            small / (weight * (small / l) + (1.0 - weight) * (small / r))
                        };
                    }
                }
                ensure!(
                    m.iter().all(|v| v.is_finite()),
                    "nonfinite PCHIP derivative"
                );
                Some(m)
            }
        };
        Ok(Self {
            nodes: nodes.to_vec(),
            slopes,
        })
    }
    /// Coefficients in t=(x-left)/(right-left), in ascending powers from 0 to 3.
    /// The first two elements of each record are the inclusive interval bounds.
    pub fn segments(&self) -> Result<Vec<[f64; 6]>> {
        self.nodes
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                let [[a, y], [b, z]] = [w[0], w[1]];
                let delta = z - y;
                let (c1, c2, c3) = if let Some(m) = &self.slopes {
                    let left = (b - a) * m[i];
                    let right = (b - a) * m[i + 1];
                    (
                        left,
                        3.0 * delta - 2.0 * left - right,
                        left + right - 2.0 * delta,
                    )
                } else {
                    (delta, 0.0, 0.0)
                };
                let row = [a, b, y, c1, c2, c3];
                ensure!(
                    row.iter().all(|v| v.is_finite()),
                    "segment coefficients exceed floating-point range"
                );
                Ok(row)
            })
            .collect()
    }
    /// Continue with the tangent at the nearest endpoint for a labelled extrapolation.
    pub fn evaluate_extended(&self, x: f64) -> Result<f64> {
        let last = self.nodes.len() - 1;
        let edge = if x < self.nodes[0][0] {
            0
        } else if x > self.nodes[last][0] {
            last
        } else {
            return self.evaluate(x);
        };
        let other = if edge == 0 { 1 } else { last - 1 };
        let [a, y] = self.nodes[edge];
        let slope = self.slopes.as_ref().map_or_else(
            || (self.nodes[other][1] - y) / (self.nodes[other][0] - a),
            |m| m[edge],
        );
        let result = y + slope * (x - a);
        ensure!(result.is_finite(), "nonfinite tangent extrapolation");
        Ok(result)
    }
    pub fn evaluate(&self, x: f64) -> Result<f64> {
        ensure!(
            x.is_finite() && x >= self.nodes[0][0] && x <= self.nodes[self.nodes.len() - 1][0],
            "query outside interpolation interval"
        );
        let i = self.nodes.partition_point(|p| p[0] < x);
        if self.nodes[i][0] == x {
            return Ok(self.nodes[i][1]);
        }
        let [a, ya] = self.nodes[i - 1];
        let [b, yb] = self.nodes[i];
        let h = b - a;
        let t = (x - a) / h;
        let u = 1.0 - t;
        let y = if let Some(m) = &self.slopes {
            (1.0 + 2.0 * t) * u * u * ya + t * u * u * (h * m[i - 1]) + t * t * (3.0 - 2.0 * t) * yb
                - t * t * u * (h * m[i])
        } else {
            u * ya + t * yb
        };
        ensure!(
            y.is_finite(),
            "interpolated value exceeds floating-point range"
        );
        Ok(y)
    }
}

/// Tridiagonal natural spline equations in terms of second derivatives.
fn natural_slopes(h: &[f64], d: &[f64]) -> Result<Vec<f64>> {
    let n = h.len();
    let mut diag = vec![1.0; n + 1];
    let mut rhs = vec![0.0; n + 1];
    for i in 1..n {
        diag[i] = 2.0 * (h[i - 1] + h[i]);
        rhs[i] = 6.0 * (d[i] - d[i - 1]);
        if i > 1 {
            let factor = h[i - 1] / diag[i - 1];
            diag[i] -= factor * h[i - 1];
            rhs[i] -= factor * rhs[i - 1];
        }
        ensure!(
            diag[i].is_finite() && diag[i] > 0.0 && rhs[i].is_finite(),
            "ill-scaled spline system"
        );
    }
    for i in (1..n).rev() {
        rhs[i] = (rhs[i] - h[i] * rhs[i + 1]) / diag[i];
    }
    let mut m: Vec<_> = (0..n)
        .map(|i| d[i] - h[i] * (2.0 * rhs[i] + rhs[i + 1]) / 6.0)
        .collect();
    m.push(d[n - 1] + h[n - 1] * (rhs[n - 1] + 2.0 * rhs[n]) / 6.0);
    ensure!(
        m.iter().all(|v| v.is_finite()),
        "nonfinite spline derivative"
    );
    Ok(m)
}
