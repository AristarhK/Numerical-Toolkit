use ntk_integration::{integrate, Method::*};
#[test]
fn unequal_panels_and_reversed_orientation() {
    let mut p = [-2.0_f64, -1.7, -0.5, 1.3, 2.0].map(|x| [x, x * x + 2.0 * x - 3.0]);
    let exact = 16. / 3. - 12.;
    assert!((integrate(&p, Simpson).unwrap() - exact).abs() < 1e-12);
    p.reverse();
    assert!((integrate(&p, Simpson).unwrap() + exact).abs() < 1e-12);
    assert_eq!(
        integrate(&[[0., 1.], [0.25, 1.5], [1., 3.]], Trapezoid).unwrap(),
        2.
    );
}
#[test]
fn rejects_missing_or_disordered_panels() {
    assert!(integrate(&[[0., 1.], [1., 2.]], Simpson).is_err());
    assert!(integrate(&[[2., 2.], [1., 1.], [3., 5.]], Trapezoid).is_err());
    assert!(integrate(&[[1., f64::NAN], [2., 2.]], Trapezoid).is_err());
}
