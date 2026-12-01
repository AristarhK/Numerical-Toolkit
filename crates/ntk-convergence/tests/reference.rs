use ntk_convergence::*;
#[test]
fn power_law_with_known_limit() {
    let levels = [0.125_f64, 0.25, 0.5, 1.0].map(|h| [h, 10. + 4. * h * h]);
    let r = series(&levels, 1.25, 0.01).unwrap();
    let e = &r.estimates[0];
    assert_eq!(e.extrapolated, 10.);
    assert_eq!(e.observed_order, 2.);
    assert_eq!(e.gci_fine_absolute, 1.25 / 16.);
    assert_eq!(r.consecutive_orders_consistent, Some(true));
    assert_eq!(
        series(&levels[..3], 1.25, 0.1)
            .unwrap()
            .consecutive_orders_consistent,
        None
    );
    assert_eq!(
        sensitivity(&[[1., 5.], [2., 8.], [4., 14.]]).unwrap(),
        [3., 3.]
    );
}
#[test]
fn rejects_divergence_oscillation_and_mismatched_refinement() {
    for levels in [
        [[1., 1.], [2., 0.], [4., 1.]],
        [[1., 1.], [2., 1.], [4., 2.]],
        [[1., 1.], [2., 2.], [5., 8.]],
    ] {
        assert!(richardson(levels, 1.25).is_err());
    }
}
