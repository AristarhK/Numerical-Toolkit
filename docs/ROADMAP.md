# Development plan

## 0.1 — Numerical Foundation

Working foundation: core contracts, bisection and Brent–Dekker, ask/tell, CLI, synthetic solver, export, tests and measurements, the results of which are stored in the [report 0.1](../STATUS-0.1.md).

The following tasks within the roots are: Secant, Newton–Raphson, and Ridder; each has its own applicability conditions, budgets, diagnostics, and independent reference tasks. The addition of methods should not change the contract of the external solver.

## 0.2 — Portable Desktop

Implemented GUI on egui/eframe, manual continuation of experiments, automatic start of synthetic heater, table and graph. SQLite stores the history and waiting point. Workspace and export directory is selected by the user. Full JSON state CLI can be imported through `--import`. Prepared packing methods GUI together with CLI for Linux x86_64 and Windows x64. Approved platforms, launch results and dimensions are given in [report 0.2](../STATUS-0.2.md).

## 0.3 — Solver Connect

Generic Solver, COMSOL Batch and MAPDL Batch have been implemented, sequential queue, cancellation, timeouts and cache. Automatic root search is available in CLI and GUI. Generic Solver has been tested on ngspice 44.2. Process protocol has been tested for COMSOL and MAPDL. To complete the verification of these two integrations, run reference models on licensed installations. [Report 0.3](../STATUS-0.3.md)

## 0.4 — Numerical Acceleration

External studies are available through the GUI and `ntk-cli study`. Independent sweep points are performed through the Rayon pool. [Study guide](NUMERICAL_ACCELERATION.md) · [Protocol 0.4](../STATUS-0.4.md)

- `ntk-optimize`: Golden Section and Brent Minimization, followed by Nelder–Mead, Powell, L-BFGS-B, Differential Evolution, CMA-ES; Boundaries, min/max and budget.
- `ntk-sampling`: Uniform/Random, LHS, Sobol, and Adaptive Sweep. Local interpolation error does not guarantee the detection of all features of an unknown function.
- `ntk-interpolation`: linear interpolation, splines, PCHIP, regression, Chebyshev, least squares and RBF.
- `ntk-convergence`: Richardson, GCI, observable order, spatial/temporal convergence and sensitivity to settings.
- Parallel execution of independent tasks; nalgebra and Rayon are entered where they are required by the algorithm.

## 0.5 — Advanced Numerical Toolkit

Gaussian process regression and conventional kriging, Bayesian optimization for expected improvement, two-tier optimization with GP correction and global sensitivity of Morris and Sobol. Table numerical integration is implemented. Anderson/Aitken requires an iterative mapping contract, and to regularize inverse tasks requires an observation operator, a noise model and a regularization selection criterion. These capabilities remain promising. [Description of methods](ADVANCED_TOOLKIT.md) · [Protocol 0.5](../STATUS-0.5.md)

## 1.0 — Universal Engineering SDK

SDK v1 provides ABI C, Rust interface, optional Python module and JSON schemas. All types of numerical research and step-by-step root search are supported. Verification covers analytical problems, batch runs and calls to the finished library by C- and Python clients. [SDK Guidelines](SDK.md) · [Protocol 1.0](../STATUS.md)

## Release criteria

Each milestone requires a runnable example, tests, formatting, Clippy, a portable build and recorded measurements. Industrial integration also requires validation with the corresponding external solver and model.

## 1.1 · Surrogate modeling

Shipped GP kernels, trend estimation, ARD, incremental updates, fold-local tuning, hierarchical model selection, independent interval calibration and budgeted active sampling. [Evidence and limitations](SURROGATES_1.1.md)

## Engineering Optimization and subsequent releases

| Version | Capability | Status | Acceptance criterion |
|---|---|---|---|
| 1.2 | Measured operating point | Implemented | Restore both endpoints and continue a verified Brent step after a crash without a duplicate solve |
| 1.2 | Small-sample surrogate comparison | Implemented | Separate measured interpolation and extrapolation errors, and label all rows in a dense sweep |
| 1.2 | NSGA-II and constrained Pareto front | Implemented | Check feasibility, nondominance, coverage of a known front and the evaluation budget |
| Follow-up to 1.2 | NSGA-III | Planned | Verify reference-direction coverage on a many-objective DTLZ problem |
| Follow-up to 1.2 | MOEA/D | Planned | Compare a decomposition front to an independently computed reference at equal budget |
| Follow-up to 1.2 | Multi-objective Bayesian optimization | Planned | Demonstrate feasible hypervolume improvement on held-out evaluations |
| 1.3 | Constrained Bayesian proposals | Implemented for independent scalar constraints | Check feasibility predictions and count objective and constraint evaluations separately |
| Follow-up to 1.2 | Robust optimization | Planned | Verify worst-case or risk-quantile performance on independent perturbations |
| Follow-up to 1.2 | Trust-region optimization | Planned | Check radius updates, acceptance and bounded convergence against reference problems |
| 1.2 and follow-up | Mixed and conditional variables | Continuous and integer coordinates supported in NSGA-II. Categorical and conditional variables planned | Enforce integral coordinates now. Test inactive branches and categorical choices before shipping them |
| 1.3 and later | PlasmaMesh and adaptive fidelity | Fidelity and line mesh implemented. PlasmaMesh provider planned | Run a real mesh adaptation, track model/mesh identities, check discretization error and verify accuracy versus cost |
| 1.4 | Distributed execution | Planned | Recover interrupted remote jobs, deduplicate results and enforce license/concurrency limits |
| Later research | POD/ROM | Planned | Build a basis on training snapshots and validate projection and output errors on independent full-order solutions |
| Later research | Automatic algorithm selection across study types | Planned | Compare selection with fixed methods using held-out problem families and equal budgets |

For 1.9 we propose integrating POD/ROM and automatic method selection into an opt-in workflow, subject to independent validation of both capabilities above. For 2.0 we propose validating the complete local and distributed workflow on reference engineering problems, with a documented upgrade path for saved 1.x studies and SDK clients. These are planning targets. No release date has been set.

Each shipped method needs a normal CLI/GUI/SDK entry point, a portable example, regression coverage and an independent numerical check. [1.2 acceptance](ENGINEERING_1.2.md)

## Adaptive engine follow-up

For 1.4, prioritize licensed-solver acceptance, adaptive trust-radius updates and profiling of cross-fitted depth searches under a fixed accuracy and wall-time budget. The present local expert has one split. Recursive local cascades need boundary and data-scarcity tests. Windows hard process-memory enforcement needs native job-object tests.

| Experimental direction | Gate before implementation or promotion |
|---|---|
| Symbolic regression | Domain-safe expression search, held-out accuracy and a measured complexity budget |
| Physics-informed AHGP | Validated differential or integral operators and independent physical reference data |
| Sparse GP and inducing points | Bound uncertainty and error loss against exact GP at the same memory budget |
| Recursive local cascades | Measure continuity, coverage and benefit over smooth two-expert blends |
| Neural mesh providers | A maintained external exchange format, physical labels, quality metrics and independent three-dimensional tests |
