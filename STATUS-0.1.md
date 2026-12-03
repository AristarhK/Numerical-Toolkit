# NTK 0.1.0 - Actual state

Date: **1 December 2026, Europe/Moscow**, an independent working prototype of the Numerical Foundation in the `/workspace/Numerical-Toolkit` repository, initial status: Git repository with a single LICENSE file; no dependency on other user projects.

## Implemented

- Cargo Workspace: `ntk-core`, `ntk-roots`, `ntk-runtime`, `ntk-adapters`, `ntk-cli`; version 0.1.0, private `publish=false`, Cargo.lock.
- Typed `Solver`: named parameters and units, model ID/hash, required accuracy, Study, allowable time, outputs, statuses, convergence, diagnostics and metadata. Units are not converted silently.
- Bisection and safeguarded Brent–Dekker with secant and inverse quadratic interpolation; absolute/relative argument tolerance, residual tolerance, two budgets, history and reasons for completion, NaN/Inf verification, stagnation, conditional outward-round interval error estimation.
- Deterministic ask/tell. The full JSON state includes the waiting point, internal state, tolerances, budgets, history, and solver results. The download is checked by playing numerical transcript; schema errors and conflicting data are rejected.
- Runtime uses a single algorithm for manual and automatic mode. Unsuccessful automatic attempts are accounted for in the general budget and recorded separately. Non-convergent/non-numerical/incomplete/inappropriate results will not be accepted. Save via a temporary adjacent file, sync and rename; one writer per experiment.
- CLI: `root`, `manual start/ask/tell/export`, `demo`, `benchmark`. JSON on stdout, error messages and tracing on stderr. Manual `tell --value` takes the original output value, such as temperature, and subtracts the target.
- Synthetic analytical adapter heater; CSV / JSON history, reproduced images of the experiment, Markdown-reports and SVG-graphics.
- Russian documentation, native Linux/Windows packaging scripts, optional SciPy development scripts and memory measurement. Python/SciPy is not necessary for a ready-made application.

## Confirmed inspections

Platform: Linux x86_64, glibc 2.41, AMD EPYC 9V74. Toolchain: `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`. The declaration of MSRV in Cargo.toml does not mean a separate check of the old toolchain; the specified stable is verified.

| Verification | Actual outcome |
|---|---|
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed. |
| `cargo test --workspace --locked` | **43 tests, 0 failures** |
| `cargo build --release --locked -p ntk-cli` | Passed. |
| `cargo build --release --locked --offline -p ntk-cli` | Passed after the initial loading of dependencies |
| Analytical Tasks / Retention / Refusal | 5 core + 4 adapter + 16 roots + 12 runtime + 6 CLI tests |
| Comparison with SciPy 1.17.0 | 12 results relative to analytics + 12 pairwise checks, passed |

Tests include polynomials, transcendental functions, multiple and multiple roots, poor conditioning, breaks, limit `f64`, incorrect input, budgets, solver failure/failure, cancellation, damage to JSON and continuation from individual processes. Cyrillic and space paths tested on Linux. Optimization modules in 0.1lau no, so Rosenbrock/Himmelb/Rastrigin/Ackley is not yet implemented.

SciPy testing: [protocol](benchmarks/reference-scipy.md), [data](benchmarks/reference-scipy.json), [script](scripts/validate-scipy.py). Python and Rust time were not compared. Independent additional scratch runs of 784 analytical cases were used for review; they are not among the 43 repository tests.

## Actual measurements

Build: release, `opt-level=s`, thin LTO, one codegen unit, strip, panic=abort. Executable file **1,510,184 bytes** (1,510 MB/1,440 MiB), significantly below the target 50 MB. SHA-256: `fc2f9e7a86f3f8627378f5455d25637fc0be50eb625432560ffcda26b6c77119`.

Example heater: **synthetic** model `T(P)=20+12P−0.04P²`, P in kW, T in °C, range [1;100], target 500. Root ≈47,530492340404 kW. To search for the root, the same `x_abs=1e-8`, `x_rel=1e-10`, `f_abs=1e-8`, limits 100 iterations and 200 calculations are set.

| Method | Calculations | Power, kW | Residual, °C | Stoppage. |
|---|---:|---:|---:|---|
| Uniform Sweep, step 0.5 kW | 199 | 47,5 | −0,25 | Grid exhausted; no tolerance reached |
| Bisection | 35 | 47,530492338701 | −1,396e-8 | Bracket width; criterion for residual not separately met |
| Brent–Dekker | 8 | 47,530492340404 | 3,979e-13 | Residual tolerance |

Sweep and root finding achieve different accuracy, so the 199/8 ratio is not a win for the same accuracy. This is not a COMSOL/ANSYS calculation or physical validation.

Report with full stories and graphs: [heater](benchmarks/heater-demo/report.md) Benchmark Numerical Core: 10,000 repetitions of each of 6 task-method combinations, one warm-up ruled out, history and memory allocation enter during the call:

| Function | Bisection: calls/medium, ns | Brent: call/medium, ns |
|---|---:|---:|
| x²−2 | 30 / 683,4 | 8 / 314,2 |
| cos(x)−x | 26 / 767,3 | 6 / 293,3 |
| The heater | 35 / 903,1 | 8 / 335,9 |

The times refer to the specified machine and the specific launch, include the history and overhead of the cycle; no statistical confidence was built. You cannot transfer these times to third-party solvers. [Reference measurements](benchmarks/latest/measurements.json), [report](benchmarks/latest/report.md), [encirclement](benchmarks/environment.json). The observed peak of RSS finished CLI - **2,196 KIB** with a separate long run; the sample every 5 ms, 639 measurements, the last 5 ms may not be included in the sample. Memory is measured separately on Linux. `/proc/PID/status:VmHWM`, with the verification of the executable file; the result and limitations of the method [memory.json](benchmarks/memory.json)It's a reproduction. `python3 scripts/measure-memory.py`.

## Portability and limitations

Linux distribution: `portable/NTK-Portable-linux-x86_64`, archive nearby. It contains only CLI, documentation and examples; large engineering results are not included in the supply; small synthetic reports are included as examples. Package less than 50 MB; exact dimensions and SHA are recorded in [build.json](benchmarks/build.json). Run does not require installation, Rust/Python/Java, network authorization or administrator rights. Basic application does not contain network client, telemetry and external launcher.

The archive is unpacked and the CLI is tested from the catalog with spaces and Cyrillic under uid=1000, with PATH only `/usr/bin:/bin`: root search, demo and save/continue manual passed. The verified `root` under `strace -e trace=network` did not fulfill network system calls.

The GNU binary uses the standard `libc.so.6`, `libm.so.6`, `libgcc_s.so.1` and loader. The largest version of the required characters is **GLIBC_2.34**. In fact, the launch is tested on glibc 2.41; other Linux distributions and musl have not yet been tested.

**Windows 10/11 x64 is not assembled or verified** prepared portable code, MSVC target with static CRT and PowerShell packaging; native build and run without dev-toolchain. Linux verification is not considered a Windows validation.

- In 0.1 there are no GUI/egui, SQLite, Generic/COMSOL/ANSYS launch, queues, cache, parallel scheduler, TXT and customizable CSV/JSON import. CSV/JSON is implemented as export and state preservation; manual input via CLI. The rest of the algorithms are not replaced by stubs.
- On synchronous `Solver`, cancellation is cooperative between computations: an already running third-party call cannot be interrupted. The time_limit field in the contract is not an implementation of process timeout.
- When runtime fails, the `BudgetExhausted` returns; the roots report retains only accepted values and does not declare convergence; the state saves errors separately; invalid manual input is not counted as performed calculation.
- There is no conversion of units, parser of arbitrary formulas, control of physical validity, or guarantee of detection of features of an unknown function. The error of the argument in brackets is conditional regarding the continuity and reliability of the signs of the function. Machine zero residual does not prove the zero error of the argument.
- JSON schema 1, download limit 16 MiB, one writer. The replay test detects state contradictions but does not certify the authenticity/immutability of the external physical model. model_hash is set by the model owner.
- The existing MIT `LICENSE` is intact, no new open license has been added, no repository has been published, and the license status must be determined by the owner before distribution.

## Launch and follow-up tasks

```sh
cd /workspace/Numerical-Toolkit
./portable/NTK-Portable-linux-x86_64/ntk-cli --help
./portable/NTK-Portable-linux-x86_64/ntk-cli demo --output results/heater
```

Source: `cargo build --release --locked`. Rust is installed in `/workspace/.tools` on this Cloud machine; add `/workspace/.tools/cargo/bin` to PATH for redevelopment, specify `CARGO_HOME=/workspace/.tools/cargo` and `RUSTUP_HOME=/workspace/.tools/rustup`. These directories are not included in the distribution and are not needed by the user of the ready-made CLI.

[Management](docs/USER_GUIDE.md) describes real-world manual experience and export. Nearby works: native Windows verification/CI, then NTK 0.2 - egui, SQLite, history and portable desktop. Stage 0.3 - Generic process runner with timeout/cancel/stdout/stderr, then tested Batch adapters COMSOL and MAPDL. Plan: [ROADMAP.md](docs/ROADMAP.md).
