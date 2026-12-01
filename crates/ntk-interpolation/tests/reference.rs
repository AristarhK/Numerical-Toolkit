use ntk_interpolation::*;
#[test]
fn knots_range_and_natural_spline() {
    let data = [[0., 0.], [1., 1.], [2., 0.]];
    for method in [Method::Linear, Method::NaturalCubic, Method::Pchip] {
        let c = Interpolant::new(&data, method).unwrap();
        for [x, y] in data {
            assert_eq!(c.evaluate(x).unwrap(), y);
        }
        assert!(c.evaluate(-0.1).is_err());
        assert!(c.evaluate(f64::NAN).is_err());
        let y = match method {
            Method::Linear => 0.5,
            Method::Pchip => 0.75,
            Method::NaturalCubic => 0.6875,
        };
        assert!((c.evaluate(0.5).unwrap() - y).abs() < 1e-14);
    }
    assert!(Interpolant::new(&[[0., 1.], [0., 3.]], Method::Linear).is_err());
}
#[test]
fn scaled_least_squares_and_gaussian_basis() {
    let pts = [[99., 1.], [100., 0.], [101., 1.], [102., 4.]];
    for kind in [Fit::Polynomial { degree: 2 }, Fit::Chebyshev { degree: 2 }] {
        let m = Approximation::new(&pts, kind).unwrap();
        assert!((m.evaluate(101.5).unwrap() - 2.25).abs() < 1e-12);
    }
    let m = Approximation::new(
        &pts,
        Fit::GaussianRbf {
            shape: 1.5,
            regularization: 0.0,
        },
    )
    .unwrap();
    for [x, y] in pts {
        assert!((m.evaluate(x).unwrap() - y).abs() < 1e-11);
    }
    assert!(Approximation::new(
        &[[0., 1.], [0., 2.], [1., 2.]],
        Fit::Polynomial { degree: 2 }
    )
    .is_err());
}
