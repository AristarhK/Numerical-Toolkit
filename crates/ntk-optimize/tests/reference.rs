use anyhow::Result;
use ntk_optimize::*;
#[test]
fn scalar_min_max_boundary_and_budgets() -> Result<()> {
    for m in [Method::GoldenSection, Method::Brent] {
        let r = bounded(m, [-4., 8.], Options::default(), |x| {
            Ok((x[0] - 1.25).powi(2))
        })?;
        assert_eq!(r.stop, Stop::ArgumentTolerance, "{m:?}");
        assert!((r.best.point[0] - 1.25).abs() < 2e-6);
        let r = bounded(
            m,
            [-4., 8.],
            Options {
                goal: Goal::Maximize,
                ..Default::default()
            },
            |x| Ok(x[0]),
        )?;
        assert_eq!(r.best.point, [8.]);
        let r = bounded(
            m,
            [-1., 2.],
            Options {
                max_evaluations: 2,
                ..Default::default()
            },
            |x| Ok(x[0]),
        )?;
        assert_eq!(r.evaluations, 2);
        assert_eq!(r.stop, Stop::EvaluationLimit);
    }
    Ok(())
}
#[test]
fn all_box_methods_respect_limits_and_find_two_dimensional_optimum() -> Result<()> {
    for m in [
        Method::NelderMead,
        Method::Powell,
        Method::Lbfgsb,
        Method::DifferentialEvolution,
        Method::CmaEs,
    ] {
        let f = |x: &[f64]| {
            assert!(x.iter().all(|v| (-3.0..=3.0).contains(v)));
            Ok(5.0 - (x[0] + 1.0).powi(2) - 2.0 * (x[1] - 1.5).powi(2))
        };
        let opt = Options {
            goal: Goal::Maximize,
            max_evaluations: 6000,
            ..Default::default()
        };
        let r = optimize_box(m, &[[-3., 3.]; 2], &[0., 0.], opt, f)?;
        assert!((r.best.value - 5.0).abs() < 1e-8, "{m:?} {r:?}");
        assert!(
            matches!(
                r.stop,
                Stop::ArgumentTolerance | Stop::GradientTolerance | Stop::FunctionTolerance
            ),
            "{m:?} {:?}",
            r.stop
        );
        for budget in [1, 3] {
            let r = optimize_box(
                m,
                &[[-3., 3.]; 2],
                &[0., 0.],
                Options {
                    max_evaluations: budget,
                    ..opt
                },
                f,
            )?;
            assert_eq!(r.stop, Stop::EvaluationLimit, "{m:?}");
            assert_eq!(r.evaluations, budget);
        }
    }
    Ok(())
}
#[test]
fn invalid_options_and_failed_objectives_are_reported() {
    assert!(bounded(Method::Brent, [1., 1.], Options::default(), |_| Ok(0.)).is_err());
    assert!(
        bounded(Method::Brent, [-1., 1.], Options::default(), |_| Ok(
            f64::NAN
        ))
        .is_err()
    );
    for m in [Method::Powell, Method::CmaEs, Method::Lbfgsb] {
        assert!(optimize_box(
            m,
            &[[-3., 3.]; 2],
            &[0., 0.],
            Options::default(),
            |_| anyhow::bail!("solver failed")
        )
        .unwrap_err()
        .to_string()
        .contains("solver failed"));
    }
}
