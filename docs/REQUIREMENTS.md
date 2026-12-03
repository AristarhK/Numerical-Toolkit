# NTK 1.0 requirements

Version 1.0 adds a stable front-end for studies and step-by-step root finding. The contract and verifiable formats are listed in the [SDK guide](SDK.md).

The composition 0.5 includes Gaussian process models, Bayesian and two-level optimization, Morris, Sobol and tabular integration.

## Numerical Acceleration

One-dimensional and multidimensional optimization, sampling and adaptive sweeps, interpolation and least squares, grid and temporal convergence analysis. Independent points of a uniform grid or multidimensional plan can be executed in parallel. Working examples for GUI and CLI are attached to a portable assembly. [Composition and parameters](NUMERICAL_ACCELERATION.md)

## Solver Connect

`ntk-adapters` runs configured Generic, COMSOL Batch and MAPDL Batch profiles. CLI and GUI keep the progress of root search. CLI also takes the queue of independent points. When you stop, the logs and files of a particular run remain. Cache takes into account the model, its declared dependencies, program, settings and full query. Industrial adapters are open for validation on licensed installations. [Examples of profiles and commands](SOLVER_CONNECT.md)

## Portable Desktop

| Requirement 0.2 | Implementation |
|---|---|
| Native interface | `ntk-gui` on egui/eframe, executable file `ntk`, languages RU and EN |
| Working area | Selection of method, interval, purpose, tolerances and budget, manual input and analytical demonstration |
| Monitoring of calculations | Next point, current reason for stopping, measurement table, graph of the residual module, journal |
| History and continuation | `ntk-storage`SQLite with full verifiable snapshot, transactions and audit verification |
| Retention of user data | Pathway `--workspace`Transfer of the full CLI state through `--import`Export catalogue CSV/JSON |
| Portable kit | GUI and CLI for the same platform in the same directory. The target limit of useful files is 50 MB. |

The test protocols, sizes, and scope of the tests on Linux and Windows are stored in the [STATUS.md](../STATUS.md).

## Numerical Foundation

Step 0.1 formed the core and the CLI. This function is included in 0.2.

| Requirement 0.1 | Implementation/verification |
|---|---|
| Rust Stable Workspace | Five crates, Cargo.lock, no dependence on other user projects |
| Independent Numerical Core | `ntk-roots`, without GUI and file I/O |
| Bisection and Brent–Dekker | Tolerances for x and residual, limits, history, reasons for stopping |
| Incorrect data | Check boundaries, tolerances, NaN/Inf, waiting for the ask/tell point |
| Solver-interface | Typed parameters/units, model, study, accuracy, outputs, status/convergence |
| Manual mode. | Serialized state and CLI start/ask/tell/export |
| Demonstration | Clearly synthetic heater, two methods and uniform sweep |
| Exports | JSON and CSV; demo also creates SVG and Markdown report |
| Checks. | `cargo fmt`, `cargo clippy`, `cargo test`Release build and CLI measurements |
| Portability | Ready-made CLI does not need Rust/Python/Java; custom paths; local state |
| Facts report | `STATUS.md` and results of measurements |

## Target requirements for the next phases

Windows 10/11 x64 and Linux x86_64 are target platforms. Verification of Linux is not a substitute for checking Windows. Distribution size up to 50 MB is the target limit; the current actual size should be taken from the `STATUS.md`, not from this requirement.

Parallel performance of sweeps is available in 0.4.

Secant, Newton-Raphson, Ridder and the rest of the methods from the full task have not yet been implemented, promising methods are listed in the `ROADMAP.md`.

A COMSOL or MAPDL batch run requires a separate solver installation.

## Non-functional limitations

- The basic program does not require registration, cloud authorization, telemetry, or networking.
- The history, tolerances, method and identifiers of the model must be stored for reproduction.
- Unsuccessful calculation cannot be substituted for function value.
- The value of the root in brackets is conditional with respect to continuity.
- The original engineering models do not change.
- The user selects the results directory; the entry to the system directories is not required.
- A new open license is not added. The repository retains the pre-existing MIT `LICENSE`; its status remains with the owner.
