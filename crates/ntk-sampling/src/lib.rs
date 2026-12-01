//! One-dimensional uniform and interpolation-error-driven sampling.
#![forbid(unsafe_code)]
use anyhow::{ensure, Result};
use serde::Serialize;
use std::collections::VecDeque;
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Sample {
    pub x: f64,
    pub value: f64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    LocalTolerance,
    EvaluationLimit,
    Stagnation,
}
#[derive(Debug, Serialize)]
pub struct AdaptiveReport {
    pub samples: Vec<Sample>,
    pub stop: Stop,
    pub evaluations: usize,
}

pub fn uniform([a, b]: [f64; 2], count: usize) -> Result<Vec<f64>> {
    ensure!(
        a.is_finite() && b.is_finite() && a < b && (b - a).is_finite(),
        "invalid finite interval"
    );
    ensure!(count >= 2, "uniform sweep needs at least two points");
    let mut xs = Vec::new();
    xs.try_reserve_exact(count)?;
    for i in 0..count {
        let x = if i == count - 1 {
            b
        } else {
            a + (b - a) * (i as f64 / (count - 1) as f64)
        };
        ensure!(
            xs.last().is_none_or(|&prev| x > prev),
            "grid spacing below floating-point resolution"
        );
        xs.push(x);
    }
    Ok(xs)
}

/// Test each interval at its midpoint, retaining probes and bisecting intervals
/// whose linear prediction misses the observed value. This is a local indicator.
pub fn adaptive<F: FnMut(f64) -> Result<f64>>(
    bounds: [f64; 2],
    initial_count: usize,
    abs_tol: f64,
    rel_tol: f64,
    budget: usize,
    mut eval: F,
) -> Result<AdaptiveReport> {
    ensure!(
        abs_tol.is_finite()
            && rel_tol.is_finite()
            && abs_tol >= 0.0
            && rel_tol >= 0.0
            && (abs_tol > 0.0 || rel_tol > 0.0),
        "invalid sampling tolerances"
    );
    ensure!(budget >= initial_count, "budget smaller than initial grid");
    let mut sample = |x| -> Result<Sample> {
        let value = eval(x)?;
        ensure!(value.is_finite(), "nonfinite sample at {x}");
        Ok(Sample { x, value })
    };
    let mut samples = uniform(bounds, initial_count)?
        .into_iter()
        .map(&mut sample)
        .collect::<Result<Vec<_>>>()?;
    let mut todo: VecDeque<_> = samples.windows(2).map(|w| (w[0], w[1])).collect();
    let mut stop = Stop::LocalTolerance;
    while let Some((a, b)) = todo.pop_front() {
        if samples.len() >= budget {
            stop = Stop::EvaluationLimit;
            break;
        }
        let x = a.x + 0.5 * (b.x - a.x);
        if x <= a.x || x >= b.x {
            stop = Stop::Stagnation;
            break;
        }
        let m = sample(x)?;
        let prediction = a.value * 0.5 + b.value * 0.5;
        let scale = a.value.abs().max(b.value.abs()).max(m.value.abs());
        if (m.value - prediction).abs() > abs_tol + rel_tol * scale {
            todo.push_back((a, m));
            todo.push_back((m, b));
        }
        samples.push(m);
    }
    samples.sort_by(|a, b| a.x.total_cmp(&b.x));
    Ok(AdaptiveReport {
        evaluations: samples.len(),
        samples,
        stop,
    })
}

#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Design {
    Random,
    LatinHypercube,
    Sobol,
}
/// Generate a reproducible design in a box. Sobol uses the unshifted Joe–Kuo
/// sequence beginning at zero; a seed applies only to the randomized designs.
pub fn design(
    method: Design,
    bounds: &[[f64; 2]],
    count: usize,
    seed: Option<u64>,
) -> Result<Vec<Vec<f64>>> {
    use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
    ensure!(
        count > 0
            && !bounds.is_empty()
            && bounds
                .iter()
                .all(|[a, b]| a.is_finite() && b.is_finite() && a < b && (b - a).is_finite()),
        "invalid design size or bounds"
    );
    let n = bounds.len();
    let mut rng = StdRng::seed_from_u64(seed.unwrap_or(42));
    let mut rows: Vec<Vec<f64>> = match method {
        Design::Random => (0..count)
            .map(|_| (0..n).map(|_| rng.gen()).collect())
            .collect(),
        Design::LatinHypercube => {
            let mut rows: Vec<_> = (0..count).map(|_| Vec::with_capacity(n)).collect();
            let mut strata: Vec<_> = (0..count).collect();
            for _ in 0..n {
                strata.shuffle(&mut rng);
                for (row, &k) in rows.iter_mut().zip(&strata) {
                    row.push((k as f64 + rng.gen::<f64>()) / count as f64);
                }
            }
            rows
        }
        Design::Sobol => {
            ensure!(
                n <= 100 && seed.is_none(),
                "unshifted Sobol supports up to 100 dimensions and takes no seed"
            );
            sobol::Sobol::<f64>::new(n, &sobol::params::JoeKuoD6::minimal())
                .take(count)
                .collect()
        }
    };
    for row in &mut rows {
        for (v, [a, b]) in row.iter_mut().zip(bounds) {
            *v = (a + (b - a) * *v).clamp(*a, *b);
        }
    }
    Ok(rows)
}
