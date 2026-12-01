use ntk_sampling::*;
#[test]
fn grids_reproduce_and_adapt() {
    assert_eq!(uniform([0., 1.], 5).unwrap(), vec![0., 0.25, 0.5, 0.75, 1.]);
    let line = adaptive([0., 1.], 3, 1e-8, 0., 20, |x| Ok(2. * x + 1.)).unwrap();
    assert_eq!(line.stop, Stop::LocalTolerance);
    assert_eq!(line.evaluations, 5);
    let curve = adaptive([0., 1.], 3, 0.001, 0., 500, |x| Ok(x * x * x)).unwrap();
    assert_eq!(curve.stop, Stop::LocalTolerance);
    assert!(
        curve.samples.iter().filter(|s| s.x > 0.5).count()
            > curve.samples.iter().filter(|s| s.x < 0.5).count()
    );
    assert_eq!(
        adaptive([0., 1.], 3, 1e-8, 0., 4, |x| Ok(x * x))
            .unwrap()
            .stop,
        Stop::EvaluationLimit
    );
}
#[test]
fn known_sobol_prefix_and_latin_stratification() {
    let bounds = [[0., 1.]; 2];
    let p = design(Design::Sobol, &bounds, 4, None).unwrap();
    assert_eq!(
        p,
        [
            vec![0., 0.],
            vec![0.5, 0.5],
            vec![0.75, 0.25],
            vec![0.25, 0.75]
        ]
    );
    for method in [Design::Random, Design::LatinHypercube] {
        let p = design(method, &bounds, 16, Some(3)).unwrap();
        assert_eq!(p, design(method, &bounds, 16, Some(3)).unwrap());
        if matches!(method, Design::LatinHypercube) {
            for i in 0..2 {
                let mut cells: Vec<_> = p.iter().map(|x| (x[i] * 16.) as usize).collect();
                cells.sort();
                assert_eq!(cells, (0..16).collect::<Vec<_>>());
            }
        }
    }
}
