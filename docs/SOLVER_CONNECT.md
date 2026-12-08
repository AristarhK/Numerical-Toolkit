# Connecting an external solver

From the extracted kit select the solver connection page or use the commands below. The bundled generic heater starts as a separate process and computes a synthetic temperature. At 47.5 kW it returns 499.75 °C. With target 500 °C and bounds of 1–100 kW, Brent–Dekker finds about 47.53049 kW in eight evaluations.

```sh
./ntk-cli solver inspect --profile adapters/generic/profile.json
./ntk-cli solver evaluate --profile adapters/generic/profile.json --parameters '{"P":47.5}'
./ntk-cli solver run --profile adapters/generic/profile.json --lower 1 --upper 100 --target 500 --state experiments/heater.json --output results/heater
./ntk-cli solver resume --profile adapters/generic/profile.json --state experiments/heater.json --output results/heater
./ntk-cli solver queue --profile adapters/generic/profile.json --jobs adapters/generic/queue.json --checkpoint experiments/queue.json
```

Use `.\ntk-cli.exe` on Windows. CLI profile, job, state, checkpoint and output paths are relative to the current directory. `--workspace DIR` selects the cache and run directories. Repeating a cached evaluation returns `metadata.cache = "hit"`. Repeat a queue with the same jobs and checkpoint to continue it. Scalar `solver run` accepts one input and one target output. Use `--quantity` if the profile exposes multiple outputs. The newer operating-point study can also hold other inputs fixed. [Operating points](ENGINEERING_1.2.md)

## Profile version 1

Use a trusted profile. Its executable runs with the current user's permissions. Relative executable, model and resource paths resolve from the profile directory.

| Field | Meaning |
|---|---|
| `driver.kind` | `generic`, `comsol_batch` with `study`, `comsol_method` with a method-call `tag`, or `mapdl_batch` |
| `executable`, `model` | Absolute or profile-relative paths. Windows uses a native executable |
| `model_id`, `solver_revision` | Identify the model and revisions of the solver, settings and external dependencies |
| `resources` | Map flat run-directory filenames to source files, e.g. `{"mesh.dat":"geometry/v2.dat"}`. NTK hashes the staged dependencies |
| `inputs`, `outputs` | Named quantities and exact units, e.g. `{"P":"kW"}`, `{"T":"degC"}`. Use `1` for dimensionless quantities |
| `prefix_args`, `args` | Arguments before and after the driver's built-in arguments. Each string is passed separately |
| `input_template` | Optional text input. MAPDL renders its APDL model as the input deck |
| `output_file`, `output_format` | Flat filename and parser configuration for JSON, delimited or numerical tables |
| `timeout_ms`, `success_codes`, `cache` | Positive time limit, accepted exit codes (default [0]), and optional SQLite caching |
| `discard_input`, `residual_limit` | Optionally discard private inputs after verified success or require a measured residual below a threshold |

Templates and argument strings support `{{model}}`, `{{request}}`, `{{output}}`, named values such as `{{param:P}}`, `{{input}}` for generated input and `{{accuracy}}` when supplied. Each evaluation gets a private run directory, request, launch manifest and separate stdout/stderr logs. Exit status, output status, convergence, requested units and finite values are checked. Timeouts and cancellation terminate the process group. Failed outputs stay available for inspection.

## Cache identity and model changes

A request records the full parameter map and units, requested outputs, accuracy, study settings, time limit and model identity. The identity includes the profile, model, declared resources and executable. Bump `solver_revision` when an external library or setting changes outside the files NTK hashes. SQLite keeps verified results. Reading a cached value records lookup time separately from the original solve time. Use the same workspace to reuse results. A different model/profile revision needs its own checkpoint.

## Engineering examples

The portable Generic Solver includes a heater, peak and two-load circuits and an ngspice profile template. The ngspice power-transfer case has an analytical maximum of 25 mW at a load of 1000 Ω. A licensed installation and validated model are needed for COMSOL and MAPDL engineering results. [COMSOL](COMSOL_INTEGRATION.md) · [MAPDL](ANSYS_INTEGRATION.md) · [Exchange contract](SOLVER_INTERFACE.md)

## Fidelity, resources and failure records

Profiles can define `fidelity_controls`, an `exit_status` map and a `limits` object such as `{"pool":"solver-seats","slots":2,"threads":4,"memory_mib":2048}`. Cooperating profiles sharing a license pool must share a workspace, pool name and slot count. The adapter holds an OS file lock during the child execution. Thread settings use solver environment variables. Linux uses `prlimit --as` for an address-space ceiling. Windows records the memory request without enforcing that ceiling. Queue admission and process execution each have a timeout. `solver inspect` reports visible resources.

A delimited table can use `"select":{"t":1,"P":2}` to choose exactly one sweep/time row. Coordinate matching is exact after parsing a number. The profile maps as many scalar output columns as it declares. The solver model determines which Global Evaluation or result table its export writes.

Every staged attempt produces `execution.json` with status, parameters, units, fidelity, model digest, revision, elapsed time, verified result when available, and log names. Nonconverged, missing and ambiguous results stay out of the training archive. Failures before staging can return directly to the caller. The outer application can retain its checkpoint and diagnose the failure. A successful receipt protects completed work. Interruption before a durable receipt can require a retry.

For external NSGA-II studies add a simple `checkpoint` run name. The workspace holds the definition, per-evaluation receipts and `front.json` under `pareto/<name>/`. Repeating the job replays its seeded proposals, verifies receipt identities and resumes evaluation. Budget counts proposals. Separate counters expose unique points, duplicate proposals, replayed receipts, cache hits and new solver calls. [Operator field checks](RELEASE_1.3.md)
