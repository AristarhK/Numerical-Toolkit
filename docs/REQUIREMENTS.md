# NTK 1.0 requirements

This document records the requirements of the 1.0 release and its preceding milestones. The roadmap tracks subsequent releases. [Roadmap](ROADMAP.md)

| Milestone | Required behavior | Evidence |
|---|---|---|
| Numerical Foundation, 0.1 | Standalone Rust workspace with a lockfile. Bisection and Brent–Dekker accept typed outputs, check endpoint signs and nonfinite values, enforce tolerances and budgets, and record a reproducible ask/tell history. The CLI exports JSON and CSV. The synthetic heater also exports SVG and Markdown. | [Numerical methods](NUMERICAL_METHODS.md) · [0.1 results](../STATUS-0.1.md) |
| Portable Desktop, 0.2 | Native English/Russian desktop interface. Set the method, interval, target, tolerances and budget. Show the next input, measurements, residual graph, log and stop reason. Resume transactions from SQLite, import a CLI state, and export an audit history. | [0.2 results](../STATUS-0.2.md) |
| Solver Connect, 0.3 | Use Generic, COMSOL Batch and MAPDL Batch profiles. Support queued evaluations, cancellation and timeouts. Preserve run logs and diagnostic files. Cache identity covers the model, declared resources, executable, settings and request. | [Solver guide](SOLVER_CONNECT.md) · [0.3 results](../STATUS-0.3.md) |
| Numerical Acceleration, 0.4 | Run scalar and multivariate optimization, sampling, adaptive sweeps, interpolation, least squares and spatial or temporal convergence studies. Evaluate independent design points in parallel. | [Study guide](NUMERICAL_ACCELERATION.md) · [0.4 results](../STATUS-0.4.md) |
| Advanced Numerical Toolkit, 0.5 | Fit Gaussian processes, run Bayesian and two-level optimization, compute Morris and Sobol sensitivity measures, and integrate tabulated data. | [Advanced methods](ADVANCED_TOOLKIT.md) · [0.5 results](../STATUS-0.5.md) |
| Universal Engineering SDK, 1.0 | Provide stable external study and step-by-step root operations, a C ABI, Rust interface, optional Python bindings, schemas and examples. Package the GUI and CLI alongside the library. | [SDK contract](SDK.md) · [Release verification](RELEASE_1.0.0_VERIFICATION.md) |

## Portability and reproducibility

Target Windows 10/11 x64 and Linux x86_64. Measure the extracted file payload against the 50 MB target and verify each platform separately. The standalone application runs offline. Users select a writable workspace and use the native GUI or CLI without installing a developer toolchain. COMSOL and MAPDL batch profiles require the corresponding solver installation. [Package status](../STATUS.md)

Keep model identity, method, tolerances, solver outputs and history for each experiment. Preserve the original engineering model and record failed evaluations separately from valid function values. Bracketed root guarantees assume continuity and reliable signs. The project retains its MIT license. [Solver contract](SOLVER_INTERFACE.md) · [License](../LICENSE)
