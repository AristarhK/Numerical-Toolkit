# Numerical studies introduced in 0.4

Open **Numerical studies** in the portable GUI, select a preset, edit its JSON and run it. Table-based jobs work with supplied observations. Optimization and external sweeps need a matching solver profile. The GUI displays the result and stores it in the workspace results directory.

```sh
./ntk-cli study --job examples/studies/interpolate.json
./ntk-cli study --job examples/studies/convergence.json
./ntk-cli study --job examples/studies/optimize.json --profile adapters/generic/peak/profile.json
./ntk-cli study --job examples/studies/simplex.json --profile adapters/generic/two-loads/profile.json --output results/loads.json
./ntk-cli study --job examples/studies/adaptive.json --profile adapters/generic/peak/profile.json
./ntk-cli study --job examples/studies/uniform.json --profile adapters/generic/peak/profile.json
```

On Windows use `.\ntk-cli.exe`. The report includes the original job. For solver-backed studies inspect model identity, ordered parameter names and units. An exhausted optimization budget returns the best observed point and a stop reason. An unmet tolerance produces a nonzero CLI exit status.

## Bounded optimization

Use `kind:"optimize"`, an output `quantity`, named `bounds` and `options.goal` of `minimize` or `maximize`. The default multivariate start is the box center. `max_evaluations` includes initial evaluations and finite-difference gradients.

| Method | Intended use |
|---|---|
| `golden_section`, `brent` | A unimodal scalar objective on a bounded interval. Both endpoints are checked. Brent combines parabolic interpolation and golden-section steps |
| `nelder_mead` | Bounded local simplex search. Projected vertices can produce a degenerate simplex |
| `powell` | Local direction-set optimization with bounded line searches |
| `lbfgsb` | Smooth bounded problems with one-sided finite-difference gradients |
| `differential_evolution` | DE/rand/1/bin. The population size is max(5, 10 × dimension) |
| `cma_es` | Covariance matrix adaptation with normalized coordinates and reflection at bounds |

Read `report.stop`, `report.best` and evaluation history. The search tolerances are `x_abs_tol` and `x_rel_tol`. L-BFGS-B also uses `gradient_tol` and `f_rel_tol`. Seeded stochastic methods default to seed 42. A candidate found on a multimodal landscape may be a local optimum.

The two-load example maximizes total power from two independent 10 V sources. The analytical optimum is 0.0375 W at 1000 and 2000 Ω. For ngspice, configure the local executable and run `./ntk-cli study --job examples/studies/load-power.json --profile adapters/generic/ngspice-power/profile.json`. The single-load maximum is 0.025 W at 1000 Ω.

## Sweeps and sampling designs

- `uniform` evaluates an inclusive one-dimensional grid of `points` coordinates.
- `adaptive` starts with `initial_points`. At each midpoint it checks the linear interpolation error against `abs_tol + rel_tol × scale`, where scale is the maximum absolute value of the three measurements. Narrow features between samples can be missed.
- `design` supports seeded `random` and `latin_hypercube` sampling and Joe–Kuo `sobol` designs with up to 100 coordinates. Sobol starts with the zero point. A power-of-two sample count preserves complete sequence blocks.
- `uniform` and `design` accept 1–64 `workers`. Each evaluation has a private run directory. Reports retain design order. Set concurrency according to memory, CPU and solver licenses.

## Tabulated studies

| Kind | Inputs and result |
|---|---|
| `interpolate` | Strictly increasing [x,y] nodes, queries and method `linear`, `natural_cubic` or `pchip` |
| `approximate` | Polynomial/Chebyshev least squares of specified degree on scaled coordinates in [−1,1], with rank-checked SVD. Gaussian RBF accepts positive `shape` and optional diagonal `regularization` |
| `convergence` | Compare outputs at successive mesh or time-step levels. Inspect the observed order, estimated limiting value, convergence behavior and Grid Convergence Index |
| `sensitivity` | Local finite differences on an ordered one-dimensional table. Error depends on spacing and measurement noise |

The original interpolation/approximation jobs reject queries outside the fitted domain. In 1.2 `compare1d` explicitly labels extrapolated rows and reports their errors separately. [Engineering comparison](ENGINEERING_1.2.md)

Reproduce the original checks with `python3 scripts/validate-numerical.py --binary target/release/ntk-cli`. Supply `--ngspice /path/to/ngspice` to include the external circuit. SciPy is a development reference. [Historical validation](../STATUS-0.4.md)
