# Numerical Toolkit architecture

The portable application runs on one workstation. The GUI, CLI and SDK call `ntk-studies::execute`. JSON jobs have a tagged `kind` and use the same numerical implementation on all three entry points. The CLI supplies a progress callback and keeps stdout available for the final JSON. The GUI runs studies on a worker thread and saves results under the selected workspace. ABI v1 returns the result to the calling process.

```text
GUI (eframe) ──┐
CLI ───────────┼── ntk-studies ── numerical crates
C/Python SDK ──┘         │        roots, optimize, interpolation, surrogate,
                         │        sampling, sensitivity, integration, convergence
                         ├── ntk-runtime ── ask/tell state, atomic file replacement
                         └── ntk-adapters ── ntk-core request/result validation
                                  ├── ntk-storage ── bundled SQLite
                                  └── local child process in a private run directory
```

## From job to measurement

A batch profile declares model identity, input and output names, units, executable, resources and output format. The adapter hashes its inputs, stages private files and starts a process with explicit arguments. A successful exit, a valid status, convergence and finite outputs in the declared units are required before accepting a measurement. The numerical crates receive coordinates and scalar results. Adapters implement the exchange for Generic Solver, COMSOL Batch and MAPDL Batch. [Solver contract](SOLVER_INTERFACE.md) · [Profile guide](SOLVER_CONNECT.md)

The operating-point study queries compatible measurements from SQLite, selects or requests a bracket and drives the existing Brent–Dekker ask/tell session. Before requesting a new point it saves its intent to a locked checkpoint. A verified receipt records the input and result independently of cache settings. The next run can finish committing that step after a process interruption. An interrupted attempt without a receipt remains visible. Cached and launched requests are counted separately.

`solver run` uses `ntk-runtime::ManualExperiment` to persist a scalar search. The same runtime drives manual measurements. A pending point, method, tolerances, units, revision and evaluation history survive serialization. Loading the legacy state replays its transcript and checks consistency. The desktop catalogue stores experiments and their snapshots in SQLite. The numerical solver cache is a separate table in the same database.

## Numerical responsibilities

`ntk-roots` implements bisection and safeguarded Brent–Dekker. `ntk-optimize` implements bounded optimization and NSGA-II. `ntk-interpolation` provides interpolants and least-squares approximation. `ntk-surrogate` implements GP regression and validation-based hierarchy selection. The remaining numerical crates build sampling designs, estimate sensitivity, integrate tabulated data and assess refinement. Unit conversion, scheduling, external process control and GUI state stay outside these numerical routines.

`ntk-studies` combines these pieces. Independent samples may use a bounded local Rayon pool. Dependent root or active-learning steps wait for the preceding measurement. The mesher interface in `ntk-core` exchanges file paths, digests and units with optional providers. The binary can run without PlasmaMesh.

## Future external workers

Release 1.4 is planned to let an independent executor accept versioned evaluation requests and return verified results. This requires matching model and executable identities, tracking attempts, recovering lost workers, handling cancellation and respecting solver license limits. Today the portable application's adapter starts and supervises a local process. Persistent COMSOL server sessions and distributed work queues have separate lifecycle and verification requirements. [Roadmap](ROADMAP.md)
