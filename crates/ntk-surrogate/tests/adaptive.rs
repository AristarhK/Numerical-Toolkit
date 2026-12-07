use anyhow::Result;
use ntk_surrogate::{
    hierarchy::{Hierarchy, Method, Options},
    normalized::Fitted,
    Covariance, GaussianProcess, Kernel, Sample, Trend,
};

#[test]
fn tiny_and_large_response_units_round_trip() -> Result<()> {
    for scale in [1e-230, 1.0, 1e230] {
        let data: Vec<_> = (0..7)
            .map(|i| Sample {
                point: vec![i as f64],
                value: (1.0 + i as f64) * scale,
            })
            .collect();
        let model = Fitted::fit(&data, &Covariance::Matern32, Trend::Linear, false, 0.5)?;
        let p = model.predict(&[2.5])?;
        assert!((p.mean / scale - 3.5).abs() < 1e-10);
        assert!(p.std_dev.is_finite() && p.std_dev >= 0.);
        assert!((model.expression().evaluate(&[2.5])? / scale - 3.5).abs() < 1e-10);
    }
    Ok(())
}
#[test]
fn near_coincident_sites_use_numerical_jitter_separately_from_observation_noise() -> Result<()> {
    let samples = [
        Sample {
            point: vec![0.0],
            value: 2.0,
        },
        Sample {
            point: vec![1e-14],
            value: 2.0,
        },
    ];
    let k = Kernel {
        length_scales: vec![1.],
        signal_variance: 1.,
        noise_variance: 0.,
        mean: Some(2.),
    };
    let gp = GaussianProcess::fit(&samples, k)?;
    assert!(gp.jitter > 0. && gp.jitter < 1e-6);
    assert_eq!(gp.predict(&[0.])?.mean, 2.);
    Ok(())
}
#[test]
fn cascade_and_local_exports_reproduce_the_native_mean() -> Result<()> {
    let train: Vec<_> = (0..12)
        .map(|i| {
            let x = i as f64 / 11.;
            Sample {
                point: vec![x],
                value: (x * 9.).sin() + x,
            }
        })
        .collect();
    for method in [Method::Cascade, Method::SmoothLocal] {
        let model = Hierarchy::fit(
            &train,
            &[],
            &Options {
                methods: vec![method],
                folds: 3,
                max_depth: 2,
                ..Default::default()
            },
            || Ok(()),
        )?;
        let expr: ntk_surrogate::expression::Expression =
            serde_json::from_slice(&serde_json::to_vec(&model.expression())?)?;
        for i in 0..31 {
            let x = [i as f64 / 30.];
            assert!((expr.evaluate(&x)? - model.predict(&x)?.mean).abs() < 1e-8);
        }
        if matches!(method, Method::SmoothLocal) {
            assert!(
                (model.predict(&[0.5 - 1e-9])?.mean - model.predict(&[0.5 + 1e-9])?.mean).abs()
                    < 1e-6
            );
        }
    }
    Ok(())
}
