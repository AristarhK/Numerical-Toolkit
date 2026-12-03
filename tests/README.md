# Verification

Run `cargo test --workspace --locked` from the repository root. Tests live alongside their crates or in each crate's `tests` directory. They cover analytical root solutions, stop reasons and budgets, invalid brackets, serialization and recovery, loss of a pending result, solver units and convergence, interpolation, optimization, sampling, cache identity, SQLite transactions, SDK memory ownership and integration through the CLI.

`crates/ntk-storage/tests/catalogue.rs` opens real SQLite files and verifies concurrency, rollback on conflict, invalid snapshots and rejection of foreign databases. GUI tests exercise restored manual experiments, export, legacy state imports and plot bounds. Numerical cases use analytical functions or recorded outputs. A test double validates how an adapter invokes the process and receives a result.

For the engineering acceptance suite run `cargo build --release --workspace --locked` and `python3 scripts/validate-engineering.py --binary target/release/ntk-cli`. It includes a real external test process, signal or process interruption, a failure after writing the verified receipt, an analytic Pareto front and the historical tungsten data. It requires neither COMSOL nor an MPH file. [Validation](../docs/VALIDATION.md)
