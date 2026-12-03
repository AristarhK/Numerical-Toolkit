# Surrogate modeling, optimization and global sensitivity

Choose a preset in **Numerical studies** or use a job from `examples/studies`. The numerical code runs in the portable application. NumPy and SciPy are optional independent development references.

```sh
./ntk-cli study --job examples/studies/kriging.json
./ntk-cli study --job examples/studies/integrate.json
./ntk-cli study --job examples/studies/bayesian.json --profile adapters/generic/peak/profile.json
./ntk-cli study --job examples/studies/multi-fidelity.json --profile adapters/generic/peak/profile.json
./ntk-cli study --job examples/studies/morris.json --profile adapters/generic/two-loads/profile.json
./ntk-cli study --job examples/studies/sobol-indices.json --profile adapters/generic/two-loads/profile.json
```

## Gaussian process regression and kriging

The original `gaussian_process` uses a squared-exponential covariance with one positive length scale per dimension. `signal_variance` and `noise_variance` are variances. Fixed `mean` gives simple kriging. With an unknown constant mean the model estimates the generalized least-squares intercept. The reported standard deviation is for the latent response. Training and validation sets must be independent to evaluate interval coverage. [Kernels, trends, AHGP and calibration](SURROGATES_1.1.md)

## Bayesian optimization

The optimizer fits a GP to measured responses and selects an unevaluated candidate by expected improvement (EI), accounting for minimization or maximization. The candidate design, seed, length scale, initialization and evaluation budget are part of the job. The best reported value comes from an actual evaluation. Candidate spacing, model error and budget limit the result. Inspect the history and solver identity as well as the best point.

## Two fidelity levels

The multifidelity optimizer first evaluates the cheap model over its candidate set. At high-fidelity observations it fits a GP to the discrepancy `y_high − rho × y_low`, with user-specified scale `rho`. EI uses the corrected mean and the discrepancy uncertainty. Costs, observations and model identities are reported separately for each fidelity. The example uses two analytical heaters, 34 low-fidelity requests and six high-fidelity requests. Engineering speedup depends on the costs and agreement of the real models.

## Global sensitivity

Both methods assume independent uniform inputs on the declared intervals. `workers` controls parallel evaluations. An insufficient `max_evaluations` budget is rejected before solver execution.

| Method | Design | Interpretation |
|---|---|---|
| `morris` | trajectories × (d+1) evaluations. Use at least two trajectories and an even number of levels ≥4 | `mu` is the mean signed elementary effect, `mu_star` the mean absolute effect, and `sigma` their sample standard deviation |
| `sobol_indices` | base_points × (d+2) evaluations. The base size is a power of two ≥2. The joint 2d-dimensional Joe–Kuo design supports up to 50 factors | Jansen estimators give first-order and total-order variance contributions |

Morris effects are relative to the full input range. For y = kx the effect is k × (upper−lower). Large dispersion may reflect nonlinearity, interactions or noise. Sobol indices for a constant response are undefined. Finite-sample estimates can fall outside [0,1]. Check convergence as the base size increases. The two-load example uses 64 base points, 256 evaluations and analytical contributions of 0.8 and 0.2.

## Numerical integration

The `integrate` job accepts strictly increasing or decreasing [x,y] nodes. Reversing the order reverses the sign. Composite trapezoidal integration handles unequal intervals. Composite Simpson integration fits a quadratic through each group of three and requires an odd number of nodes ≥3. A strongly nonuniform mesh can amplify measurement errors. Integrating x² over [0,2] gives 8/3. Check convergence on a refined sampling grid.

Run `cargo test --locked --workspace` and `python3 scripts/validate-advanced.py --binary target/release/ntk-cli --ngspice /path/to/ngspice` for the numerical references and optional circuit check.
