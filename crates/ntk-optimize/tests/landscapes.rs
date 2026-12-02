//! Known two-dimensional functions used to verify local and global solvers.
use anyhow::Result;
use ntk_optimize::{optimize_box, Method, Options};
use std::f64::consts::{E, TAU};

fn solve(
    method: Method,
    bounds: [[f64; 2]; 2],
    start: [f64; 2],
    objective: fn(&[f64]) -> f64,
    tolerance: f64,
) -> Result<()> {
    let opts = Options {
        max_evaluations: 12_000,
        seed: 42,
        ..Default::default()
    };
    let mut calls = 0;
    let r = optimize_box(method, &bounds, &start, opts, |x| {
        calls += 1;
        Ok(objective(x))
    })?;
    assert_eq!(calls, r.evaluations);
    assert!(calls <= opts.max_evaluations);
    assert!((r.best.value - objective(&r.best.point)).abs() < 1e-13);
    assert!(
        r.best.value.abs() < tolerance,
        "{method:?}: {:?} at {:?}",
        r.best.value,
        r.best.point
    );
    Ok(())
}

#[test]
fn rosenbrock_curved_valley() -> Result<()> {
    solve(
        Method::NelderMead,
        [[-3., 3.]; 2],
        [-1.2, 1.],
        |x| (1. - x[0]).powi(2) + 100. * (x[1] - x[0] * x[0]).powi(2),
        1e-10,
    )
}
#[test]
fn himmelblau_multiple_minima() -> Result<()> {
    solve(
        Method::Powell,
        [[-5., 5.]; 2],
        [0.2, 0.3],
        |x| (x[0] * x[0] + x[1] - 11.).powi(2) + (x[0] + x[1] * x[1] - 7.).powi(2),
        1e-8,
    )
}
#[test]
fn rastrigin_periodic_minima() -> Result<()> {
    solve(
        Method::DifferentialEvolution,
        [[-5.12, 5.12]; 2],
        [1.3, -2.4],
        |x| 20. + x.iter().map(|z| z * z - 10. * (TAU * z).cos()).sum::<f64>(),
        1e-8,
    )
}
#[test]
fn ackley_narrow_global_minimum() -> Result<()> {
    solve(
        Method::DifferentialEvolution,
        [[-5., 5.]; 2],
        [1.3, -2.4],
        |x| {
            let r = (0.5 * (x[0] * x[0] + x[1] * x[1])).sqrt();
            let c = 0.5 * ((TAU * x[0]).cos() + (TAU * x[1]).cos());
            20. + E - 20. * (-0.2 * r).exp() - c.exp()
        },
        1e-6,
    )
}
