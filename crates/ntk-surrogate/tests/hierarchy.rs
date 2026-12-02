use anyhow::Result;
use ntk_surrogate::{
    hierarchy::{Hierarchy, Method, Options},
    Covariance, GaussianProcess, Kernel, Sample, Trend,
};

fn row(x: f64) -> Sample {
    Sample {
        point: vec![x],
        value: 2.0 + x * x,
    }
}
fn kernel() -> Kernel {
    Kernel {
        length_scales: vec![0.9],
        signal_variance: 2.0,
        noise_variance: 1e-8,
        mean: None,
    }
}

#[test]
fn universal_trend_and_increment_match_dense_refit() -> Result<()> {
    let rows = vec![row(-2.0), row(-0.2), row(0.7), row(1.3)];
    for shape in [
        Covariance::Matern32,
        Covariance::Matern52,
        Covariance::Polynomial {
            degree: 3,
            bias: 1.0,
        },
        Covariance::Periodic { period: 3.7 },
        Covariance::RationalQuadratic { alpha: 1.3 },
    ] {
        let first =
            GaussianProcess::fit_with(&rows[..3], kernel(), shape.clone(), Trend::Quadratic)?;
        let incremental = first.appended(rows[3].clone())?;
        let dense = GaussianProcess::fit_with(&rows, kernel(), shape, Trend::Quadratic)?;
        for x in [-1.4, 0.0, 2.1] {
            let a = incremental.predict(&[x])?;
            let b = dense.predict(&[x])?;
            assert!((a.mean - row(x).value).abs() < 1e-7);
            assert!((a.std_dev - b.std_dev).abs() < 1e-7);
        }
    }
    Ok(())
}
#[test]
fn nonstationary_prior_diagonal_is_used() -> Result<()> {
    let k = Kernel {
        mean: Some(0.0),
        noise_variance: 0.0,
        ..kernel()
    };
    let gp = GaussianProcess::fit_with(
        &[row(0.0)],
        k.clone(),
        Covariance::Polynomial {
            degree: 2,
            bias: 1.0,
        },
        Trend::Constant,
    )?;
    let p = gp.predict(&[1.7])?;
    let expected = k.signal_variance * ((1.0 + (1.7 / k.length_scales[0]).powi(2)).powi(2) - 1.0);
    assert!((p.std_dev.powi(2) - expected).abs() < 1e-8);
    Ok(())
}
#[test]
fn split_conformal_uses_finite_sample_rank_and_refuses_leakage() -> Result<()> {
    let train: Vec<_> = (0..8).map(|i| row(i as f64)).collect();
    let model = Hierarchy::fit(
        &train,
        &[],
        &Options {
            methods: vec![Method::Global],
            ..Default::default()
        },
        || Ok(()),
    )?;
    let calibration: Vec<_> = (0..19).map(|i| row(i as f64 + 0.25)).collect();
    assert!(model.radius(&train, &calibration[..18], 0.95)?.is_none());
    let expected = calibration
        .iter()
        .map(|s| (model.predict(&s.point).unwrap().mean - s.value).abs())
        .fold(0.0, f64::max);
    assert_eq!(model.radius(&train, &calibration, 0.95)?, Some(expected));
    assert!(model.radius(&train, &train[..1], 0.95).is_err());
    Ok(())
}
#[test]
fn low_fidelity_plus_measured_discrepancy() -> Result<()> {
    let train: Vec<_> = (0..8).map(|i| row(i as f64)).collect();
    let low: Vec<_> = train
        .iter()
        .map(|s| Sample {
            point: s.point.clone(),
            value: (s.value - 0.8) / 2.0,
        })
        .collect();
    let g = Hierarchy::fit(
        &train,
        &low,
        &Options {
            rho: 2.0,
            methods: vec![Method::Multifidelity],
            ..Default::default()
        },
        || Ok(()),
    )?;
    assert!((g.predict(&[3.0])?.mean - 11.0).abs() < 1e-5);
    Ok(())
}
