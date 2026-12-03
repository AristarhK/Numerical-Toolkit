# NTK 0.2.0 Portable Desktop

Retrieved December 1, 2026, the `ntk` graphics application and the `ntk-cli` command line are ready. Each archive has a SHA-256 file. Once unpacked, open `ntk.exe` on Windows or run `./ntk` in a Linux graphics session. The base and results can be transferred with the `--workspace` key.

| Platform | Archives | Archive bytes | Bytes of files after unpacking |
|---|---|---:|---:|
| Linux x86_64 GNU | `portable/ntk-0.2.0-linux-x86_64.tar.gz` | 3 976 653 | 8 757 647 |
| Windows x64 GNU | `portable/ntk-0.2.0-windows-x64.zip` | 3 264 104 | 6 502 743 |

Both deliveries fall within the target 50 MB. Checksums, GUI and CLI sizes and composition check results are stored in the [packing-off](benchmarks/desktop-0.2/packages.json).

## Mathematical possibilities

The `ntk-roots` solves the scalar equation `f(x)=0` by bisection and Brent–Dekker. The numerical bracket warranty requires a continuous function with a change of sign. Argument and inconsistency tolerances, iteration and computation limits. Both algorithms operate manually and analytically. 0.5 kW brute-force is implemented for comparison in the heater demonstration. Multidimensional optimization, adaptive sampling, general interpolation, integration and grid convergence analysis are in the future stages.

## That's verified.

- Stable Rust 1.100.1, Cargo.lock. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, and release build for Linux passed. In the workspace **56 gone, 0 down** tests, of which 8 are for SQLite and 5 are for desktop, including the import of this image 0.1.
- In Linux X11 open application from the unpacked archive in the catalog with spaces and Cyrillic. A manual scenario was tested with point input, process restart, continuation at the same waiting point, completion and export. All eight lines of CSV are cross-checked with JSON history. Importing a full CLI state saves history, units, and the next point. CLI and GUI share a common core.
- The assembled GUI reproduced a synthetic heater. Brent–Dekker got 47,5304923404 kW in 8 calculations. [snapshot](benchmarks/desktop-0.2/screenshot.png) and [historical comparative report 0.1](benchmarks/heater-demo/report.md) saved.
- Windows x64 GUI and CLI are assembled for `x86_64-pc-windows-gnu` with MinGW-w64. Both applications from ZIP run under Wine 10.0. CLI solved `x²−2=0`, in the graphics window running the heater, in SQLite verified completion with eight computations. Installing Rust, Python or a separate SQLite for ready-made binaries is not required. Native run on Windows 10/11 and build MSVC still require separate verification. Linux tests were conducted with glibc 2.41, in SQLite verified completion with eight computations. Installing Rust, or a separate SQLite for ready-made binaries is not required for GUI Way2.39.

## Architecture and constraints

Seven crates. `ntk-gui` uses egui/eframe, `ntk-storage` stores full verifiable states in SQLite. Write audit. If two copies of the application edit a single record, outdated changes are rejected. Russian and English interfaces show parameters, achieved criterion, residual schedule, history and diagnostics. `ntk --import` team transfers a copy of the full JSON image to the workspace. CSV/JSON export stores a numerical report.

Manual mode takes the result of calculating a third-party program in configured units. Auto start COMSOL and ANSYS, timeouts of third-party processes and caching are in step 0.3. Physical validation of models requires experimental or engineering data. [Management](docs/USER_GUIDE.md) · [Plan](docs/ROADMAP.md) · [Protocol NTK 0.1](STATUS-0.1.md).
