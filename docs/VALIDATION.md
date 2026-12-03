# Verification

For 1.2 run the following commands from the source checkout. The engineering acceptance uses archived COMSOL observations and a separate deterministic executable. It checks held-out predictions, fixed-budget Pareto quality, interrupted evaluations, profile identity and restoring a verified result without another solve. See the engineering guide for expected values and licensed workstation checks. [Engineering guide](ENGINEERING_1.2.md)

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p ntk-cli -p ntk-gui -p ntk-sdk
python3 scripts/validate-engineering.py --binary target/release/ntk-cli
python3 scripts/validate-scipy.py --binary target/release/ntk-cli --output-prefix /tmp/ntk-roots
```

For the packaged library, compile the C example and run `python3 scripts/validate-sdk.py --kit <extracted-kit> --c-client <client>`. The test exercises CLI/SDK study results, restored root sessions, C allocation and ownership, and parallel calls. The original 1.0 suite covered 14 study types. [SDK reference](SDK.md)

`scripts/validate-advanced.py` compares GP means and standard deviations with an independent linear-system solution. It verifies expected improvement, revisits sensitivity estimates from actual evaluations and checks quadrature against SciPy. `scripts/validate-numerical.py` covers optimization and interpolation. Its optional `--ngspice` argument enables the maximum-power-transfer circuit. A separate test synchronizes two external processes and checks output order. [Numerical studies](NUMERICAL_ACCELERATION.md)

For solver adapters, run the packaged examples and compare the ngspice voltage divider output with Vin/3. Use `cargo test --locked -p ntk-cli --test connect` to test child processes, recovery and cache handling. A licensed installation and reference model are required for an independent commercial solver comparison. [Solver guide](SOLVER_CONNECT.md)

## Verify desktop and SQLite in 0.2

To check, use an empty writable directory. Go through the following scenarios in the unpacked distribution of the platform for which you are recording the results.

| Script | Observable result |
|---|---|
| Create a synthetic heater with default parameters | The output report shows a stop at tolerance and a power of about 47.53049 kW. The number of points in the table coincides with the calculation counter |
| Create a manual experiment, enter `T=31.96` at `P=1`, then close the window | Re-launching with the same database restores the first step and offers `P=100` |
| Open one manual experiment in two windows and respond to one point twice | After the first accepted entry, the second window shows the revision conflict. The update shows the fixed point and its continuation |
| Export current audit history | CSV and JSON contain the same calculations as the table. File names contain identifier and audit |
| Import full `--state` from CLI through `ntk --import` | A new record opens with the same history and pending point. The original file remains available to the CLI |

Write down the executable version, the startup command, the platform, the status of the scripts passed and the size of the unpacked kit. For Windows, specify whether the program runs on the native system or under Wine. For release, the results are collected in [STATUS.md](../STATUS.md).

## Numerical checks introduced in 0.1

Numerical tests test the implementation of algorithms on functions with known properties and behavior with incorrect data. Contract tests check the semantics of requests/results. Runtime checks confirm the retention and renewal of ask/tell. These checks are not physical validation of the heater model or integration with COMSOL/ANSYS.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

Actual test numbers and performance results are recorded in the `../STATUS.md`; the current test source code is an accurate list of the tests performed.

## Task matrix

| Class class. | Testable property |
|---|---|
| Pauline. `x² − 2` | Comparison with analytical `sqrt(2)` |
| `cos(x) − x` | Transcendental simple root and known reference value |
| Root at the end | Completion without unnecessary internal steps |
| Multiple roots | Searching for one root inside an acceptable bracket, without promising to list everything |
| Red root. | No guarantee of bracket method in the absence of a change of sign |
| Gap | A narrow bracket is not proof of zero residual or continuity. |
| NaN/Inf, incorrect boundaries/tolerances | Explicit denial of diagnosis |
| Limits and brackets | Distinguish between accuracy, budget and stagnation |
| Solver failure/nonconvergence | Prohibition to use a invalid result as a function value |
| Save and ask/tell | Coincidence of automatic and resumed sequence |

SciPy recommended for independent extended comparisons `brentq`/`bisect` with the same tolerances and the recorded version. This dependency is only needed by the external verification environment; the basic Python program is not required. NTK 0.1 Comparison Archive dated December 1, 2026: [SciPy protocol](../benchmarks/reference-scipy.md), [data](../benchmarks/reference-scipy.json). The development team: `python3 scripts/validate-scipy.py`.

The `ntk-optimize/tests/landscapes.rs` tests check Rosenbrock, Himmelblau, Rastrigin and Ackley with given starting points and budgets.

## Benchmark

```sh
./target/release/ntk-cli benchmark --output benchmarks/latest --repeats 100
./target/release/ntk-cli demo --output results/heater
```

To find roots, the same required tolerances are compared. The report should store the number of calculations, iterations, actual error and residual, time and reason for the stop. The 0.5 kW Uniform Sweep is used as an engineering baseline with different sampling accuracy; it is not required to meet the strict root finding tolerance.

Microtask times depend on CPU, optimization, load, and measurable overhead. The number of computations of a function is useful for estimating expensive external calculations, but does not prove their actual acceleration. Process memory consumption and assembly size are recorded separately, indicating the method of measurement. In the absence of a measurement, it is written “not measured”.

## Reproducibility

Save Cargo.lock, rustc/cargo versions, OS/architecture, release profile, start command and settings. For a real solver, an adapter/solver version, model and its hash, Study, units, required accuracy and initial outputs are additionally needed. Reuse of history after a change in the physical model is unacceptable.
