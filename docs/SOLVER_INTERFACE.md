# External solver contract

The contract is in `ntk-core`, and its purpose is to separate the algorithm from the way the function is computed.

```rust
pub trait Solver {
    fn capabilities(&self) -> SolverCapabilities;
    fn validate(&self, request: &EvaluationRequest) -> Result<(), SolverError>;
    fn evaluate(&mut self, request: &EvaluationRequest)
        -> Result<EvaluationResult, SolverError>;
}
```

## Request data

| Field. | Meaning. |
|---|---|
| `parameters` | Ordered map of names and `Quantity { value, unit }` |
| `model_id`, `model_hash` | Identity of the physical model and its revision |
| `requested_accuracy` | Optional required accuracy |
| `study` | Structured configuration of the study |
| `time_limit_ms` | Optional wall-time limit |
| `requested_outputs` | Names of required outputs |

The parameters should be finite. The presence of a time field in a contract does not in itself create a process timeout: each adapter is required to implement and document the supported limitations. Synchronous interface 0.1 does not promise forced cancellation of arbitrary third-party API.

## Results data

The result includes `inputs`, `outputs`, `status`, `elapsed_ms`, `convergence`, `diagnostics`, and `metadata`. Inputs and outputs carry explicit units. Calculation status and convergence are checked separately. Reject failed or unconverged evaluations even when they contain a finite output.

The `validate_for(request)` checks for query and output suitability. The available features and adapter version are published via `capabilities()`. Validation and execution errors are returned via `SolverError`; they are not replaced by function zero.

The analytical adapter accepts `P` in kW and returns `T` in °C, and rejects unsupported requests. Arbitrary expressions, shell commands, and dynamic code in 0.1 are not executed.

## Connecting the algorithm

Runtime for each requested point generates a full `EvaluationRequest`, calls `validate`/`evaluate`, checks the result and extracts the selected output. `T(P) − target` is used for the target temperature. The algorithm receives only `(P, residual)`, so the new adapter does not require modification of the bisection or Brent–Dekker.

In manual mode, the request and the response are time-separated. `manual ask` offers P; the user runs his program; `manual tell --x P --value T` transmits the resulting temperature; supply the raw temperature so NTK can compute the residual. The tolerances of the numerical method and the selected target are stored together with the experiment.

The `tell_value` interprets manual input as a user confirmation of a successful and converged calculation, records this origin in diagnostics/metadata. NTK cannot verify the internal convergence of someone else's program from one entered number. The full `EvaluationResult` allows the adapter to convey it explicitly.

## Automatic exchange in 0.3

`BatchSolver` executes a contract for Generic, COMSOL Batch, and MAPDL Batch. When you open a profile, it calculates an identifier based on the content of the program, the model, its declared dependencies, profile settings, and the adapter version. The algorithms only get verified computations. Exchange rules, formats, and examples are given in [Solver Connect](SOLVER_CONNECT.md).
