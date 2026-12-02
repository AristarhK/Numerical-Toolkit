//! Composite quadrature for one-dimensional tabulated data.
#![forbid(unsafe_code)]
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Trapezoid,
    Simpson,
}
/// Simpson integrates each consecutive triple's quadratic interpolant, including
/// unequal spacings. The sample order determines the orientation of the integral.
pub fn integrate(nodes: &[[f64; 2]], method: Method) -> Result<f64> {
    ensure!(
        nodes.len() >= 2 && nodes.iter().flatten().all(|v| v.is_finite()),
        "expected at least two finite nodes"
    );
    let increasing = nodes[1][0] > nodes[0][0];
    ensure!(
        nodes.windows(2).all(|p| {
            let h = p[1][0] - p[0][0];
            h.is_finite() && h != 0. && (h > 0.) == increasing
        }),
        "abscissas must be strictly monotone with finite spacing"
    );
    let mut sum = 0.;
    let mut compensation = 0.;
    let mut add = |value: f64| -> Result<()> {
        ensure!(value.is_finite(), "quadrature panel overflows");
        let corrected = value - compensation;
        let next = sum + corrected;
        compensation = (next - sum) - corrected;
        sum = next;
        Ok(())
    };
    match method {
        Method::Trapezoid => {
            for p in nodes.windows(2) {
                add((p[1][0] - p[0][0]) * (0.5 * p[0][1] + 0.5 * p[1][1]))?;
            }
        }
        Method::Simpson => {
            ensure!(
                nodes.len() >= 3 && nodes.len() % 2 == 1,
                "composite Simpson requires an odd number of at least three nodes"
            );
            for p in nodes.windows(3).step_by(2) {
                let a = p[1][0] - p[0][0];
                let b = p[2][0] - p[1][0];
                let r = b / a;
                let weighted =
                    (2. - r) * p[0][1] + (2. + r + 1. / r) * p[1][1] + (2. - 1. / r) * p[2][1];
                add(((a + b) / 6.) * weighted)?;
            }
        }
    }
    ensure!(sum.is_finite(), "integral exceeds numeric range");
    Ok(sum)
}
