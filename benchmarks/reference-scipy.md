# NTK and SciPy root-finding comparison

Run 2026-12-01T02:21:18.987790+03:00 (Europe/Moscow), SciPy 1.17.0, Python 3.12.14.

These development checks use analytical functions and a synthetic heater.
Both implementations use xtol=1e-10 and rtol=1e-12. NTK uses f_abs_tol=0, at most 200 iterations and 400 evaluations.
SciPy maxiter bounds iterations. Evaluation counts were checked after each run.

| Problem | Algorithm | Root | Absolute error | Residual | Evaluations | Stop |
|---|---|---:|---:|---:|---:|---|
| quadratic | scipy.bisect | 1.41421356232604 | 4.706e-11 | -1.331e-10 | 37 | converged |
| quadratic | scipy.brentq | 1.414213562373136 | 4.130e-14 | 1.172e-13 | 9 | converged |
| quadratic | ntk.bisection | 1.414213562384248 | 1.115e-11 | 3.154e-11 | 37 | bracket_tolerance |
| quadratic | ntk.brent | 1.414213562373095 | 0.000e+00 | 4.441e-16 | 10 | bracket_tolerance |
| cos-minus-x | scipy.bisect | 0.7390851332456805 | 3.052e-11 | -5.108e-11 | 36 | converged |
| cos-minus-x | scipy.brentq | 0.7390851332151559 | 4.774e-15 | 7.994e-15 | 8 | converged |
| cos-minus-x | ntk.bisection | 0.7390851331874728 | 2.769e-11 | 4.634e-11 | 36 | bracket_tolerance |
| cos-minus-x | ntk.brent | 0.7390851332151607 | 0.000e+00 | 0.000e+00 | 8 | residual_tolerance |
| heater | scipy.bisect | 47.53049234041191 | 7.901e-12 | 6.469e-11 | 42 | converged |
| heater | scipy.brentq | 47.53049234040405 | 3.553e-14 | 2.842e-13 | 9 | converged |
| heater | ntk.bisection | 47.53049234041191 | 7.901e-12 | 6.469e-11 | 42 | bracket_tolerance |
| heater | ntk.brent | 47.53049234040402 | 7.105e-15 | 0.000e+00 | 9 | residual_tolerance |

All 12 analytical checks and 12 paired SciPy comparisons passed.

The methods use different stopping and return conventions. SciPy bisection returns the midpoint. NTK returns the evaluated point with the smaller residual in its bracket and bounds the full bracket width. An exact floating-point zero can stop the search even with f_abs_tol=0. The argument error bound assumes continuity and reliable signs.

Reproduce from the source directory with SciPy installed:

```sh
python3 scripts/validate-scipy.py --binary target/release/ntk-cli
```

Tested binary: `target/release/ntk-cli`; SHA-256 `fc2f9e7a86f3f8627378f5455d25637fc0be50eb625432560ffcda26b6c77119`.
Numerical data and parameters are recorded in `reference-scipy.json`.
