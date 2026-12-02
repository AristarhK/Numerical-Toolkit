use ntk_sensitivity::{Morris, Sobol};
#[test]
fn morris_linear_effects_have_direction_scale_and_zero_spread() {
    let plan = Morris::new(&[[-2., 2.], [10., 12.]], 12, 6, 31, 36).unwrap();
    let y: Vec<_> = plan
        .points()
        .iter()
        .map(|p| 3. * p[0] - 2. * p[1])
        .collect();
    let r = plan.analyze(&y).unwrap();
    for (row, expected) in r.iter().zip([12., -4.]) {
        assert!(
            (row.mu - expected).abs() < 1e-12
                && (row.mu_star - expected.abs()).abs() < 1e-12
                && row.sigma < 1e-12
        );
    }
}
#[test]
fn jansen_recovers_additive_and_interaction_effects() {
    let p = Sobol::new(&[[0., 1.]; 2], 2048, 8192).unwrap();
    let additive: Vec<_> = p.points().iter().map(|x| x[0] + 2. * x[1]).collect();
    for (v, k) in p.analyze(&additive).unwrap().iter().zip([0.2, 0.8]) {
        assert!((v.first_order - k).abs() < 0.003 && (v.total_order - k).abs() < 0.003);
    }
    let mixed: Vec<_> = p
        .points()
        .iter()
        .map(|x| (x[0] - 0.5) * (x[1] - 0.5))
        .collect();
    for v in p.analyze(&mixed).unwrap() {
        assert!(v.first_order.abs() < 0.02 && (v.total_order - 1.).abs() < 0.02);
    }
    assert!(p.analyze(&vec![1.; 8192]).is_err());
}
#[test]
fn designs_validate_budgets_and_response_shape() {
    assert!(Morris::new(&[[0., 1.]; 2], 2, 5, 0, 6).is_err());
    assert!(Morris::new(&[[0., 1.]; 2], 2, 4, 0, 5).is_err());
    assert!(Sobol::new(&[[0., 1.]; 2], 16, 63).is_err());
    assert!(Sobol::new(&[[0., 1.]], 7, 100).is_err());
    assert!(Sobol::new(&[[0., 1.]], 8, 24)
        .unwrap()
        .analyze(&[])
        .is_err());
}
